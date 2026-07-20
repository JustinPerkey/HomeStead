//! Rendering the two kinds of artifact:
//!
//! * `HOMESTEAD.md` — one file holding every project, its bundles, and a
//!   summary across the whole house.
//! * `projects/<slug>.md` — one file per project: materials, walkthrough, and
//!   the estimates behind them.
//!
//! Everything here is a pure function over already-loaded rows, so the output
//! can be tested without touching the database. Loading lives in
//! `commands::artifacts`.

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::interchange::slugify;
use crate::models::{AccessBundle, Material, Project, Step, Task};

/// Assumptions used when a task hasn't been estimated yet, so an unscored task
/// still sorts sensibly instead of falling to the bottom of every list.
const DEFAULT_IMPACT: i32 = 3;
const DEFAULT_MINUTES: i32 = 120;

// ------------------------------------------------------------ view model

#[derive(Debug, Clone)]
pub struct TaskView {
    pub task: Task,
    pub materials: Vec<Material>,
    pub steps: Vec<Step>,
    /// Slugs of the access bundles this task belongs to.
    pub bundles: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ProjectView {
    pub project: Project,
    pub tasks: Vec<TaskView>,
}

#[derive(Debug, Clone)]
pub struct BundleView {
    pub bundle: AccessBundle,
    /// Titles of the open tasks that share this access, already ranked.
    pub tasks: Vec<TaskView>,
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    pub projects: Vec<ProjectView>,
    /// Tasks with no project — one-off maintenance.
    pub loose_tasks: Vec<TaskView>,
    pub bundles: Vec<BundleView>,
    /// Tool-library names, lowercased. A material that matches one is already
    /// covered, so it prints as owned instead of as something to buy.
    pub owned_tools: HashSet<String>,
    pub generated_on: Option<chrono::NaiveDate>,
}

/// Is this material already in the tool library, by name?
pub fn is_owned(owned: &HashSet<String>, material: &Material) -> bool {
    owned.contains(&material.name.trim().to_lowercase())
}

// --------------------------------------------------------------- scoring

impl TaskView {
    /// Materials cost in cents, ignoring anything already on hand.
    pub fn materials_cents(&self) -> i32 {
        self.materials
            .iter()
            .filter_map(Material::line_total_cents)
            .sum()
    }

    /// What the job costs you to do yourself: the explicit estimate when one
    /// was given, otherwise the bill of materials.
    pub fn diy_cents(&self) -> i32 {
        self.task.diy_cost_cents.unwrap_or_else(|| self.materials_cents())
    }

    /// Midpoint of the contractor range, when a range was recorded.
    pub fn contractor_cents(&self) -> Option<i32> {
        match (
            self.task.contractor_cost_low_cents,
            self.task.contractor_cost_high_cents,
        ) {
            (Some(low), Some(high)) => Some((low + high) / 2),
            (Some(only), None) | (None, Some(only)) => Some(only),
            (None, None) => None,
        }
    }

    /// Contractor midpoint minus DIY cost. `None` when there is nothing to
    /// compare against; may be negative when hiring out is genuinely cheaper.
    pub fn savings_cents(&self) -> Option<i32> {
        Some(self.contractor_cents()? - self.diy_cents())
    }

    /// Minutes from the task estimate, falling back to the sum of its steps.
    pub fn minutes(&self) -> Option<i32> {
        self.task.diy_minutes.or_else(|| {
            let total: i32 = self.steps.iter().filter_map(|s| s.minutes).sum();
            (total > 0).then_some(total)
        })
    }

    pub fn is_open(&self) -> bool {
        !matches!(self.task.status.as_str(), "done" | "skipped")
    }

    /// Ranking within a bundle: impact first, then penalties for the hours and
    /// dollars it takes. Tuned so one point of impact outweighs about five
    /// hours of work or $500 of spend — deliberately impact-biased, because
    /// the point of the list is "what actually matters", not "what is easy".
    pub fn score(&self) -> f64 {
        let impact = self.task.impact.unwrap_or(DEFAULT_IMPACT);
        let hours = f64::from(self.minutes().unwrap_or(DEFAULT_MINUTES)) / 60.0;
        let dollars = f64::from(self.diy_cents()) / 100.0;

        f64::from(impact) * 20.0 - hours * 4.0 - dollars / 25.0
    }
}

/// Rank in place: best first, ties broken by title so output is stable.
pub fn rank(tasks: &mut [TaskView]) {
    tasks.sort_by(|a, b| {
        b.score()
            .partial_cmp(&a.score())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.task.title.cmp(&b.task.title))
    });
}

// ------------------------------------------------------------ formatting

/// Cents as `$1,234.56`.
pub fn money(cents: i32) -> String {
    let negative = cents < 0;
    let cents = cents.unsigned_abs();
    let mut digits = (cents / 100).to_string();

    // Thousands separators, inserted right to left.
    let mut grouped = String::with_capacity(digits.len() + 4);
    while digits.len() > 3 {
        let split = digits.len() - 3;
        grouped.insert_str(0, &format!(",{}", &digits[split..]));
        digits.truncate(split);
    }
    grouped.insert_str(0, &digits);

    format!("{}${grouped}.{:02}", if negative { "-" } else { "" }, cents % 100)
}

/// Minutes as `45m`, `2h 30m`, `3h`.
pub fn duration(minutes: i32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

fn skill_label(level: Option<i32>) -> &'static str {
    match level {
        Some(1) => "1 · hand tools",
        Some(2) => "2 · basic DIY",
        Some(3) => "3 · confident DIY",
        Some(4) => "4 · advanced",
        Some(5) => "5 · licensed trade",
        _ => "—",
    }
}

fn or_dash<T>(value: Option<T>, render: impl Fn(T) -> String) -> String {
    value.map_or_else(|| "—".to_string(), render)
}

// -------------------------------------------------------- master artifact

/// The single file that holds everything: summary, what to do next, the
/// bundles, and an index into the per-project files.
pub fn render_master(library: &Library) -> String {
    let mut out = String::new();
    let open: Vec<&TaskView> = library.all_tasks().filter(|t| t.is_open()).collect();

    out.push_str("# HomeStead\n\n");
    if let Some(date) = library.generated_on {
        let _ = writeln!(out, "*Generated {date}. Edit in the app, not here — this file is overwritten on every export.*\n");
    }

    render_summary(&mut out, &open);
    render_bundles(&mut out, library);
    render_projects_index(&mut out, library);
    render_loose_tasks(&mut out, library);

    out
}

fn render_summary(out: &mut String, open: &[&TaskView]) {
    let diy: i32 = open.iter().map(|t| t.diy_cents()).sum();
    let minutes: i32 = open.iter().filter_map(|t| t.minutes()).sum();
    let savings: i32 = open.iter().filter_map(|t| t.savings_cents()).sum();
    let priced = open.iter().filter(|t| t.contractor_cents().is_some()).count();

    out.push_str("## Summary\n\n");
    let _ = writeln!(out, "| | |\n| --- | --- |");
    let _ = writeln!(out, "| Open tasks | {} |", open.len());
    let _ = writeln!(out, "| Materials + DIY cost | {} |", money(diy));
    let _ = writeln!(out, "| Hands-on time | {} |", duration(minutes));
    if priced > 0 {
        let _ = writeln!(
            out,
            "| Saved vs. hiring out | {} across {priced} priced task{} |",
            money(savings),
            if priced == 1 { "" } else { "s" }
        );
    }
    out.push('\n');

    let mut next: Vec<&TaskView> = open.to_vec();
    next.sort_by(|a, b| {
        b.score()
            .partial_cmp(&a.score())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    if !next.is_empty() {
        out.push_str("### Do these first\n\n");
        out.push_str("| Task | Impact | Time | DIY | Contractor |\n| --- | --- | --- | --- | --- |\n");
        for view in next.iter().take(8) {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                view.task.title,
                or_dash(view.task.impact, |i| i.to_string()),
                or_dash(view.minutes(), duration),
                money(view.diy_cents()),
                or_dash(view.contractor_cents(), money),
            );
        }
        out.push('\n');
    }
}

/// The "while the hood is up" section — the reason the app exists.
fn render_bundles(out: &mut String, library: &Library) {
    let bundles: Vec<&BundleView> = library
        .bundles
        .iter()
        .filter(|b| b.tasks.iter().any(TaskView::is_open))
        .collect();

    if bundles.is_empty() {
        return;
    }

    out.push_str("## While the hood is up\n\n");
    out.push_str("Each group shares an access cost you only pay once. Do the whole group in one trip.\n\n");

    for view in bundles {
        let _ = writeln!(out, "### {} `{}`", view.bundle.name, view.bundle.slug);
        if let Some(description) = &view.bundle.description {
            let _ = writeln!(out, "\n{description}");
        }
        out.push('\n');

        if let Some(preconditions) = &view.bundle.preconditions {
            let _ = writeln!(out, "- **Before you start:** {preconditions}");
        }
        if let Some(setup) = view.bundle.setup_minutes {
            let _ = writeln!(
                out,
                "- **Access setup:** {} — paid once for the whole group",
                duration(setup)
            );
        }

        let open: Vec<&TaskView> = view.tasks.iter().filter(|t| t.is_open()).collect();
        let minutes: i32 = open.iter().filter_map(|t| t.minutes()).sum();
        let cost: i32 = open.iter().map(|t| t.diy_cents()).sum();
        let _ = writeln!(
            out,
            "- **Group total:** {} task{}, {}, {}\n",
            open.len(),
            if open.len() == 1 { "" } else { "s" },
            duration(minutes + view.bundle.setup_minutes.unwrap_or(0)),
            money(cost)
        );

        out.push_str("| Task | Impact | Skill | Time | DIY | Contractor |\n| --- | --- | --- | --- | --- | --- |\n");
        for task in open {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} |",
                task.task.title,
                or_dash(task.task.impact, |i| i.to_string()),
                skill_label(task.task.skill_level),
                or_dash(task.minutes(), duration),
                money(task.diy_cents()),
                or_dash(task.contractor_cents(), money),
            );
        }
        out.push('\n');
    }
}

fn render_projects_index(out: &mut String, library: &Library) {
    if library.projects.is_empty() {
        return;
    }

    out.push_str("## Projects\n\n");
    out.push_str("| Project | Status | Open | Time | DIY | Contractor | Detail |\n");
    out.push_str("| --- | --- | --- | --- | --- | --- | --- |\n");

    for view in &library.projects {
        let open: Vec<&TaskView> = view.tasks.iter().filter(|t| t.is_open()).collect();
        let minutes: i32 = open.iter().filter_map(|t| t.minutes()).sum();
        let diy: i32 = open.iter().map(|t| t.diy_cents()).sum();
        let contractor: i32 = open.iter().filter_map(|t| t.contractor_cents()).sum();
        let slug = project_slug(&view.project);

        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | [details](projects/{slug}.md) |",
            view.project.name,
            view.project.status,
            open.len(),
            duration(minutes),
            money(diy),
            if contractor > 0 { money(contractor) } else { "—".into() },
        );
    }
    out.push('\n');

    for view in &library.projects {
        if let Some(description) = &view.project.description {
            let _ = writeln!(out, "**{}** — {description}\n", view.project.name);
        }
    }
}

fn render_loose_tasks(out: &mut String, library: &Library) {
    let open: Vec<&TaskView> = library.loose_tasks.iter().filter(|t| t.is_open()).collect();
    if open.is_empty() {
        return;
    }

    out.push_str("## Standalone tasks\n\n");
    out.push_str("| Task | Room | Impact | Time | DIY |\n| --- | --- | --- | --- | --- |\n");
    for view in open {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            view.task.title,
            view.task.room.as_deref().unwrap_or("—"),
            or_dash(view.task.impact, |i| i.to_string()),
            or_dash(view.minutes(), duration),
            money(view.diy_cents()),
        );
    }
    out.push('\n');
}

// ------------------------------------------------------- project artifact

/// One project's own file: what it costs, what to buy, and how to do it.
pub fn render_project(view: &ProjectView, owned: &HashSet<String>) -> String {
    let mut out = String::new();
    let open: Vec<&TaskView> = view.tasks.iter().filter(|t| t.is_open()).collect();

    let _ = writeln!(out, "# {}\n", view.project.name);
    if let Some(description) = &view.project.description {
        let _ = writeln!(out, "{description}\n");
    }

    let minutes: i32 = open.iter().filter_map(|t| t.minutes()).sum();
    let diy: i32 = open.iter().map(|t| t.diy_cents()).sum();
    let contractor: i32 = open.iter().filter_map(|t| t.contractor_cents()).sum();

    out.push_str("| | |\n| --- | --- |\n");
    let _ = writeln!(out, "| Status | {} |", view.project.status);
    if let Some(room) = &view.project.room {
        let _ = writeln!(out, "| Room | {room} |");
    }
    if let Some(due) = view.project.due_date {
        let _ = writeln!(out, "| Due | {due} |");
    }
    let _ = writeln!(out, "| Open tasks | {} |", open.len());
    let _ = writeln!(out, "| Hands-on time | {} |", duration(minutes));
    let _ = writeln!(out, "| DIY cost | {} |", money(diy));
    if contractor > 0 {
        let _ = writeln!(
            out,
            "| Contractor | {} (save {}) |",
            money(contractor),
            money(contractor - diy)
        );
    }
    if let Some(budget) = view.project.budget_cents {
        let _ = writeln!(out, "| Budget | {} |", money(budget));
    }
    out.push('\n');

    render_shopping_list(&mut out, &open, owned);

    out.push_str("## Tasks\n\n");
    for task in &open {
        render_task_detail(&mut out, task, owned);
    }

    let done: Vec<&TaskView> = view.tasks.iter().filter(|t| !t.is_open()).collect();
    if !done.is_empty() {
        out.push_str("## Done\n\n");
        for task in done {
            let actual = task
                .task
                .actual_cost_cents
                .map(|c| format!(" — {}", money(c)))
                .unwrap_or_default();
            let _ = writeln!(out, "- {}{actual}", task.task.title);
        }
        out.push('\n');
    }

    out
}

/// Materials across the whole project, so you make one trip to the store.
/// Anything already on hand or already in the tool library still prints — it's
/// part of the job — but it's marked and costs nothing.
fn render_shopping_list(out: &mut String, tasks: &[&TaskView], owned: &HashSet<String>) {
    let lines: Vec<(&Material, &str)> = tasks
        .iter()
        .flat_map(|view| {
            view.materials
                .iter()
                .map(move |m| (m, view.task.title.as_str()))
        })
        .collect();

    if lines.is_empty() {
        return;
    }

    out.push_str("## Shopping list\n\n");
    out.push_str("| ✓ | Material | Qty | Unit | Total | Vendor | For |\n");
    out.push_str("| --- | --- | --- | --- | --- | --- | --- |\n");

    for (material, task_title) in &lines {
        let name = match &material.spec {
            Some(spec) => format!("{} ({spec})", material.name),
            None => material.name.clone(),
        };
        let (mark, cost) = match (is_owned(owned, material), material.on_hand) {
            (true, _) => ("tools", Some(0)),
            (false, true) => ("have", Some(0)),
            (false, false) => (" ", material.line_total_cents()),
        };
        let _ = writeln!(
            out,
            "| {mark} | {name} | {} | {} | {} | {} | {task_title} |",
            trim_float(material.quantity),
            material.unit,
            or_dash(cost, money),
            material.vendor.as_deref().unwrap_or("—"),
        );
    }

    let total: i32 = lines
        .iter()
        .filter(|(m, _)| !is_owned(owned, m))
        .filter_map(|(m, _)| m.line_total_cents())
        .sum();
    let _ = writeln!(out, "\n**To buy: {}**\n", money(total));
}

fn render_task_detail(out: &mut String, view: &TaskView, owned: &HashSet<String>) {
    let _ = writeln!(out, "### {}\n", view.task.title);

    let mut facts = vec![
        format!("**Impact** {}", or_dash(view.task.impact, |i| format!("{i}/5"))),
        format!("**Skill** {}", skill_label(view.task.skill_level)),
        format!("**Time** {}", or_dash(view.minutes(), duration)),
        format!("**DIY** {}", money(view.diy_cents())),
    ];
    if let Some(contractor) = view.contractor_cents() {
        let range = match (
            view.task.contractor_cost_low_cents,
            view.task.contractor_cost_high_cents,
        ) {
            (Some(low), Some(high)) if low != high => format!("{}–{}", money(low), money(high)),
            _ => money(contractor),
        };
        facts.push(format!("**Contractor** {range}"));
    }
    if view.task.permit_required {
        facts.push("**Permit required**".to_string());
    }
    let _ = writeln!(out, "{}\n", facts.join(" · "));

    if !view.bundles.is_empty() {
        let _ = writeln!(
            out,
            "Do it while: {}\n",
            view.bundles
                .iter()
                .map(|slug| format!("`{slug}`"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    if let Some(notes) = &view.task.notes {
        let _ = writeln!(out, "{notes}\n");
    }

    if !view.materials.is_empty() {
        out.push_str("**Materials**\n\n");
        for material in &view.materials {
            let (note, cost) = match (is_owned(owned, material), material.on_hand) {
                (true, _) => (" *(in your tools)*", Some(0)),
                (false, true) => (" *(on hand)*", Some(0)),
                (false, false) => ("", material.line_total_cents()),
            };
            let _ = writeln!(
                out,
                "- {} {} × {} — {}{note}",
                trim_float(material.quantity),
                material.unit,
                material.name,
                or_dash(cost, money),
            );
        }
        out.push('\n');
    }

    if !view.steps.is_empty() {
        out.push_str("**Steps**\n\n");
        for (index, step) in view.steps.iter().enumerate() {
            let mut annotation = Vec::new();
            if let Some(minutes) = step.minutes {
                annotation.push(duration(minutes));
            }
            if let Some(skill) = step.skill_level {
                annotation.push(format!("skill {skill}"));
            }
            let prefix = if annotation.is_empty() {
                String::new()
            } else {
                format!("*({})* ", annotation.join(", "))
            };

            let _ = writeln!(out, "{}. {prefix}{}", index + 1, step.instruction);
            if let Some(warning) = &step.warning {
                let _ = writeln!(out, "   > ⚠ {warning}");
            }
        }
        out.push('\n');
    }
}

/// `2` not `2.0`, but `1.5` stays `1.5`.
pub fn trim_float(value: f64) -> String {
    if (value.fract()).abs() < f64::EPSILON {
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

/// Filename for a project's artifact. The id keeps two projects with the same
/// name from overwriting each other.
pub fn project_slug(project: &Project) -> String {
    let name = slugify(&project.name);
    if name.is_empty() {
        format!("project-{}", project.id)
    } else {
        format!("{name}-{}", project.id)
    }
}

impl Library {
    pub fn all_tasks(&self) -> impl Iterator<Item = &TaskView> {
        self.projects
            .iter()
            .flat_map(|p| p.tasks.iter())
            .chain(self.loose_tasks.iter())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// chrono's timestamp types have no `Default`, and the value is never
    /// rendered, so every fixture shares one fixed instant.
    fn ts() -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 1, 1)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap()
    }

    fn material(name: &str, quantity: f64, unit_cost_cents: Option<i32>) -> Material {
        Material {
            id: 1,
            task_id: Some(1),
            project_id: None,
            name: name.into(),
            spec: None,
            quantity,
            unit: "each".into(),
            unit_cost_cents,
            vendor: None,
            sku: None,
            url: None,
            on_hand: false,
            notes: None,
            position: 0,
            created_at: ts(),
            updated_at: ts(),
        }
    }

    fn project(name: &str) -> Project {
        Project {
            id: 7,
            name: name.into(),
            room: None,
            description: None,
            status: "active".into(),
            priority: 0,
            season: None,
            due_date: None,
            budget_cents: None,
            created_at: ts(),
            updated_at: ts(),
        }
    }

    fn task(title: &str) -> Task {
        Task {
            id: 1,
            project_id: None,
            parent_task_id: None,
            title: title.into(),
            notes: None,
            room: None,
            status: "todo".into(),
            priority: 0,
            season: None,
            due_date: None,
            estimated_cost_cents: None,
            actual_cost_cents: None,
            position: 0,
            completed_at: None,
            created_at: ts(),
            updated_at: ts(),
            skill_level: Some(3),
            impact: Some(4),
            diy_minutes: Some(180),
            diy_cost_cents: Some(14_500),
            contractor_cost_low_cents: Some(45_000),
            contractor_cost_high_cents: Some(70_000),
            permit_required: false,
        }
    }

    fn view(title: &str) -> TaskView {
        TaskView {
            task: task(title),
            materials: vec![],
            steps: vec![],
            bundles: vec!["hall-bath-ceiling-open".into()],
        }
    }

    #[test]
    fn money_groups_thousands() {
        assert_eq!(money(0), "$0.00");
        assert_eq!(money(999), "$9.99");
        assert_eq!(money(123_456), "$1,234.56");
        assert_eq!(money(100_000_000), "$1,000,000.00");
        assert_eq!(money(-4_500), "-$45.00");
    }

    #[test]
    fn duration_reads_like_a_person_wrote_it() {
        assert_eq!(duration(45), "45m");
        assert_eq!(duration(120), "2h");
        assert_eq!(duration(150), "2h 30m");
    }

    #[test]
    fn savings_compare_diy_against_the_contractor_midpoint() {
        let view = view("Replace exhaust fan");
        assert_eq!(view.contractor_cents(), Some(57_500));
        assert_eq!(view.savings_cents(), Some(43_000));
    }

    #[test]
    fn diy_cost_falls_back_to_the_bill_of_materials() {
        let mut view = view("Caulk the tub");
        view.task.diy_cost_cents = None;
        view.materials = vec![material("Sealant", 3.0, Some(899))];

        assert_eq!(view.diy_cents(), 2_697);
    }

    #[test]
    fn on_hand_materials_cost_nothing_to_buy() {
        let mut view = view("Reseat the ladder hooks");
        view.task.diy_cost_cents = None;
        let mut owned = material("Extension ladder", 2.0, Some(5_000));
        owned.on_hand = true;
        view.materials = vec![owned];

        assert_eq!(view.diy_cents(), 0);
    }

    #[test]
    fn ranking_puts_high_impact_cheap_work_first() {
        let mut cheap_and_important = view("Clear the gutter");
        cheap_and_important.task.impact = Some(5);
        cheap_and_important.task.diy_minutes = Some(60);
        cheap_and_important.task.diy_cost_cents = Some(0);

        let mut expensive_and_pretty = view("Repaint the hall");
        expensive_and_pretty.task.impact = Some(2);
        expensive_and_pretty.task.diy_minutes = Some(600);
        expensive_and_pretty.task.diy_cost_cents = Some(30_000);

        let mut tasks = vec![expensive_and_pretty, cheap_and_important];
        rank(&mut tasks);

        assert_eq!(tasks[0].task.title, "Clear the gutter");
    }

    #[test]
    fn unestimated_tasks_still_rank() {
        let mut bare = view("Look at the crawlspace");
        bare.task.impact = None;
        bare.task.diy_minutes = None;
        bare.task.diy_cost_cents = None;

        // Defaults, not a panic and not negative infinity.
        assert!(bare.score() > 0.0, "score was {}", bare.score());
    }

    #[test]
    fn master_artifact_covers_summary_bundles_and_index() {
        let library = Library {
            projects: vec![ProjectView {
                project: Project {
                    room: Some("hall bath".into()),
                    description: Some("Fan, light, and paint.".into()),
                    budget_cents: Some(80_000),
                    ..project("Hall Bath Refresh")
                },
                tasks: vec![view("Replace exhaust fan")],
            }],
            loose_tasks: vec![],
            bundles: vec![BundleView {
                bundle: AccessBundle {
                    id: 1,
                    slug: "hall-bath-ceiling-open".into(),
                    name: "Hall bath ceiling open".into(),
                    description: None,
                    room: Some("hall bath".into()),
                    preconditions: Some("breaker off".into()),
                    setup_minutes: Some(45),
                    created_at: ts(),
                    updated_at: ts(),
                },
                tasks: vec![view("Replace exhaust fan")],
            }],
            owned_tools: HashSet::new(),
            generated_on: None,
        };

        let markdown = render_master(&library);

        assert!(markdown.contains("## Summary"));
        assert!(markdown.contains("## While the hood is up"));
        assert!(markdown.contains("hall-bath-ceiling-open"));
        assert!(markdown.contains("projects/hall-bath-refresh-7.md"));
        assert!(
            markdown.contains("$430.00"),
            "expected the savings roll-up in:\n{markdown}"
        );
    }

    #[test]
    fn project_artifact_has_a_shopping_list_and_steps() {
        let mut task_view = view("Replace exhaust fan");
        let mut fan = material("Panasonic FV-0511VQ1", 1.0, Some(11_800));
        fan.vendor = Some("Home Depot".into());
        task_view.materials = vec![fan];
        task_view.steps = vec![Step {
            id: 1,
            task_id: 1,
            position: 0,
            instruction: "Kill the breaker.".into(),
            minutes: Some(10),
            skill_level: Some(1),
            warning: Some("Verify dead before touching wire.".into()),
            created_at: ts(),
            updated_at: ts(),
        }];

        let markdown = render_project(
            &ProjectView {
                project: project("Hall Bath Refresh"),
                tasks: vec![task_view],
            },
            &HashSet::new(),
        );

        assert!(markdown.contains("## Shopping list"));
        assert!(markdown.contains("Home Depot"));
        assert!(markdown.contains("**To buy: $118.00**"));
        assert!(
            markdown.contains("- 1 each × Panasonic FV-0511VQ1 — $118.00"),
            "quantity and unit belong together, before the name:\n{markdown}"
        );
        assert!(markdown.contains("1. *(10m, skill 1)* Kill the breaker."));
        assert!(markdown.contains("⚠ Verify dead"));
    }

    /// Something in the tool library still belongs on the list — you need it to
    /// do the job — but it's marked and it isn't money to spend.
    #[test]
    fn a_material_you_already_own_is_marked_and_not_counted() {
        let mut task_view = view("Replace exhaust fan");
        task_view.materials = vec![
            material("Panasonic FV-0511VQ1", 1.0, Some(11_800)),
            material("Drywall saw", 1.0, Some(1_500)),
        ];

        let owned = HashSet::from(["drywall saw".to_string()]);
        let markdown = render_project(
            &ProjectView {
                project: project("Hall Bath Refresh"),
                tasks: vec![task_view],
            },
            &owned,
        );

        assert!(markdown.contains("Drywall saw"), "owned items stay listed");
        assert!(
            markdown.contains("| tools | Drywall saw |"),
            "expected the owned mark in:\n{markdown}"
        );
        assert!(
            markdown.contains("**To buy: $118.00**"),
            "the saw shouldn't be in the total:\n{markdown}"
        );
        assert!(
            markdown.contains("- 1 each × Drywall saw — $0.00 *(in your tools)*"),
            "the task's own materials should say so too:\n{markdown}"
        );
    }
}
