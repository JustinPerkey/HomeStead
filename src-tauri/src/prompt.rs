//! The prompt wrapper: turns local data into text you can paste into any AI,
//! with the format rules attached so whatever comes back can be pasted
//! straight into `import_markdown`.
//!
//! The wrapper does the formatting so the user never has to. They pick a goal,
//! copy, paste into whatever chat they like, and paste the reply back.

use std::fmt::Write as _;

use crate::artifact::{money, trim_float, TaskView};
use crate::error::{Error, Result};
use crate::models::{AccessBundle, Tool};

/// What the user wants the AI to do. Each goal changes the instruction, not
/// the format — the reply always comes back as HomeStead blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PromptGoal {
    /// Fill in missing time, skill, cost, and contractor pricing.
    Estimate,
    /// Write the step-by-step walkthrough.
    Steps,
    /// Rewrite the walkthrough at the depth you need with the tool in hand.
    Walkthrough,
    /// Work out the bill of materials.
    Materials,
    /// Suggest which tasks share an access and should be done in one trip.
    Bundle,
    /// Propose tasks that aren't on the list yet.
    Brainstorm,
}

impl PromptGoal {
    fn instruction(self) -> &'static str {
        match self {
            Self::Estimate => {
                "Fill in every missing estimate: `diy_minutes`, `skill`, `impact`, `diy_cost`, \
                 and `contractor_cost` as a low-high range for my area. Keep the values that \
                 are already there unless they are clearly wrong, and say why in `## Notes` \
                 when you change one."
            }
            Self::Steps => {
                "Write the `## Steps` walkthrough for each task. Annotate every step with its \
                 own time and skill, and add a `!!` warning to any step where getting it wrong \
                 is dangerous or expensive."
            }
            Self::Walkthrough => {
                "Rewrite `## Steps` as the full shop walkthrough I will follow with the tool in \
                 my hand. Assume I have never done this job. Give every step its exact \
                 measurements, fastener and material sizes, tool settings, the order things come \
                 apart and go back together, how to tell the step went right before I move on, \
                 and the mistake people usually make there. One action per step — twenty precise \
                 steps beat five vague ones, so expand anything already listed rather than \
                 repeating it. Annotate every step with its own time and skill, and put a `!!` \
                 warning on any step where a mistake is dangerous or expensive. Return the \
                 `## Materials` list unchanged unless the detail turns up something missing."
            }
            Self::Materials => {
                "Work out the `## Materials` list for each task: everything I have to buy, with \
                 quantities, units, real unit prices, and where to get it. Note anything that \
                 needs sizing or measuring first in `## Notes` rather than guessing."
            }
            Self::Bundle => {
                "Group these tasks by shared access — what has to be opened, shut off, or \
                 climbed onto before the work starts. Return one `type: bundle` block per group, \
                 then return each task again with its `bundles:` line filled in. A task can \
                 belong to more than one group."
            }
            Self::Brainstorm => {
                "Suggest maintenance and improvement tasks I have not listed yet, given what is \
                 already here. Return them as new task blocks with `id: new`, fully estimated. \
                 Prefer things that prevent damage over things that only look nicer."
            }
        }
    }
}

/// The format contract handed to the AI. Written as rules rather than prose
/// because models follow a numbered list far more reliably.
const FORMAT_RULES: &str = r#"## How to reply

Reply with HomeStead blocks and nothing else — no preamble, no summary at the end.

1. Wrap every block in a fence tagged `homestead`.
2. Start each block with `---` frontmatter and close it with `---`.
3. Keep the `id:` line exactly as given. For something new, write `id: new`.
4. Money is plain dollars: `145.00` or `$145.00`. Contractor pricing is a range: `450-700`.
5. Time is `90m`, `1.5h`, or `2 days`. `skill` and `impact` are integers 1-5.
6. Materials are one per line: `- name | qty unit | $unit price | vendor`. Add `| on hand: yes` for anything I already own.
7. Steps are a numbered list. Prefix the annotation: `1. (30m, skill 2) Do the thing.` Put safety callouts after `!!` at the end of the step.
8. `bundles:` is a comma-separated list of slugs — reuse the slugs you were given rather than inventing new spellings.
9. If you are unsure of a number, still give your best estimate and explain the uncertainty in `## Notes`. Never leave a field out silently.

### Scales

- **skill** — 1 hand tools and patience, 2 basic DIY, 3 confident DIY, 4 advanced, 5 licensed trade.
- **impact** — 1 cosmetic, 2 nice to have, 3 real quality-of-life, 4 fixes a real problem, 5 prevents damage or failure."#;

/// Build the text to paste into a chat window.
pub fn build(
    goal: PromptGoal,
    tasks: &[TaskView],
    bundles: &[AccessBundle],
    tools: &[Tool],
    context: Option<&str>,
) -> Result<String> {
    if tasks.is_empty() && goal != PromptGoal::Brainstorm {
        return Err(Error::Invalid(
            "select at least one task before building a prompt".into(),
        ));
    }

    let mut out = String::new();
    out.push_str(
        "You are helping me plan work on my own house. I keep everything in a local app \
         called HomeStead, and I will paste your reply straight back into it.\n\n",
    );

    if let Some(context) = context.map(str::trim).filter(|c| !c.is_empty()) {
        let _ = writeln!(out, "## About my situation\n\n{context}\n");
    }

    let _ = writeln!(out, "## What I need\n\n{}\n", goal.instruction());

    if !bundles.is_empty() {
        out.push_str("## Access bundles already defined\n\n");
        for bundle in bundles {
            let _ = write!(out, "- `{}` — {}", bundle.slug, bundle.name);
            if let Some(preconditions) = &bundle.preconditions {
                let _ = write!(out, " (needs: {preconditions})");
            }
            out.push('\n');
        }
        out.push('\n');
    }

    if !tools.is_empty() {
        out.push_str(
            "## Tools and materials I already own\n\nDon't have me buy these again. If a task \
             needs something that isn't here, say so in `## Notes` and put it in `## Materials` \
             with a real price.\n\n",
        );
        for tool in tools {
            out.push_str(&tool_line(tool));
        }
        out.push('\n');
    }

    if !tasks.is_empty() {
        out.push_str("## My tasks\n\n");
        for task in tasks {
            out.push_str(&render_block(task));
            out.push('\n');
        }
    }

    out.push_str(FORMAT_RULES);
    out.push('\n');
    Ok(out)
}

/// One owned tool as a bullet: enough to tell a 12V driver from an 18V one,
/// and to know a consumable is nearly out.
fn tool_line(tool: &Tool) -> String {
    let mut out = format!("- {}", tool.name);

    let detail: Vec<&str> = [
        tool.brand.as_deref(),
        tool.model_number.as_deref(),
        tool.platform.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !detail.is_empty() {
        let _ = write!(out, " ({})", detail.join(", "));
    }
    if tool.quantity > 1 {
        let _ = write!(out, " ×{}", tool.quantity);
    }

    out.push('\n');
    out
}

/// One task as a fenced interchange block — the same shape the parser reads,
/// so a reply that echoes the input unchanged still round-trips.
pub fn render_block(view: &TaskView) -> String {
    let task = &view.task;
    let mut out = String::from("```homestead\n---\ntype: task\n");

    let _ = writeln!(out, "id: {}", task.id);
    let _ = writeln!(out, "title: {}", task.title);
    if let Some(room) = &task.room {
        let _ = writeln!(out, "room: {room}");
    }
    if let Some(season) = &task.season {
        let _ = writeln!(out, "season: {season}");
    }
    let _ = writeln!(out, "status: {}", task.status);

    let _ = writeln!(out, "bundles: {}", join_or_unknown(&view.bundles));
    let _ = writeln!(out, "skill: {}", scalar(task.skill_level));
    let _ = writeln!(out, "impact: {}", scalar(task.impact));
    let _ = writeln!(
        out,
        "diy_minutes: {}",
        task.diy_minutes.map_or_else(unknown, |m| m.to_string())
    );
    let _ = writeln!(
        out,
        "diy_cost: {}",
        task.diy_cost_cents.map_or_else(unknown, money)
    );
    let _ = writeln!(out, "contractor_cost: {}", contractor_range(view));
    let _ = writeln!(
        out,
        "permit_required: {}",
        if task.permit_required { "yes" } else { "no" }
    );
    out.push_str("---\n");

    out.push_str("\n## Materials\n");
    if view.materials.is_empty() {
        // Not a bullet on purpose: the parser skips it, so an untouched echo
        // of this block doesn't import a material called "none yet".
        out.push_str("_none yet — please fill this in_\n");
    } else {
        for material in &view.materials {
            let _ = write!(
                out,
                "- {} | {} {}",
                material.name,
                trim_float(material.quantity),
                material.unit
            );
            if let Some(cost) = material.unit_cost_cents {
                let _ = write!(out, " | {}", money(cost));
            }
            if let Some(vendor) = &material.vendor {
                let _ = write!(out, " | {vendor}");
            }
            if material.on_hand {
                out.push_str(" | on hand: yes");
            }
            out.push('\n');
        }
    }

    out.push_str("\n## Steps\n");
    if view.steps.is_empty() {
        out.push_str("_none yet — please write these_\n");
    } else {
        for (index, step) in view.steps.iter().enumerate() {
            let mut annotation = Vec::new();
            if let Some(minutes) = step.minutes {
                annotation.push(format!("{minutes}m"));
            }
            if let Some(skill) = step.skill_level {
                annotation.push(format!("skill {skill}"));
            }
            let prefix = if annotation.is_empty() {
                String::new()
            } else {
                format!("({}) ", annotation.join(", "))
            };

            let _ = write!(out, "{}. {prefix}{}", index + 1, step.instruction);
            match &step.warning {
                Some(warning) => {
                    let _ = writeln!(out, " !! {warning}");
                }
                None => out.push('\n'),
            }
        }
    }

    if let Some(notes) = task.notes.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        let _ = write!(out, "\n## Notes\n{notes}\n");
    }

    out.push_str("```\n");
    out
}

/// `unknown` rather than an omitted line: a missing field reads as "nothing to
/// do here", where `unknown` is an explicit request to fill it in.
fn unknown() -> String {
    "unknown".to_string()
}

fn scalar(value: Option<i32>) -> String {
    value.map_or_else(unknown, |v| v.to_string())
}

fn join_or_unknown(slugs: &[String]) -> String {
    if slugs.is_empty() {
        "none".to_string()
    } else {
        slugs.join(", ")
    }
}

fn contractor_range(view: &TaskView) -> String {
    match (
        view.task.contractor_cost_low_cents,
        view.task.contractor_cost_high_cents,
    ) {
        (Some(low), Some(high)) if low != high => format!("{}-{}", money(low), money(high)),
        (Some(value), _) | (None, Some(value)) => money(value),
        (None, None) => unknown(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interchange::parse_document;
    use crate::models::{Material, Step, Task, Tool};

    fn ts() -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 1, 1)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap()
    }

    fn view() -> TaskView {
        TaskView {
            task: Task {
                id: 12,
                project_id: Some(7),
                parent_task_id: None,
                title: "Replace exhaust fan".into(),
                notes: Some("Existing duct is 3 in.".into()),
                room: Some("hall bath".into()),
                status: "todo".into(),
                priority: 2,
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
            },
            materials: vec![Material {
                id: 1,
                task_id: Some(12),
                project_id: None,
                name: "Panasonic FV-0511VQ1".into(),
                spec: None,
                quantity: 1.0,
                unit: "each".into(),
                unit_cost_cents: Some(11_800),
                vendor: Some("Home Depot".into()),
                sku: None,
                url: None,
                on_hand: false,
                notes: None,
                position: 0,
                created_at: ts(),
                updated_at: ts(),
            }],
            steps: vec![Step {
                id: 1,
                task_id: 12,
                position: 0,
                instruction: "Kill the breaker.".into(),
                minutes: Some(10),
                skill_level: Some(1),
                warning: Some("Verify dead first.".into()),
                created_at: ts(),
                updated_at: ts(),
            }],
            bundles: vec!["hall-bath-ceiling-open".into()],
        }
    }

    /// The whole design rests on this: what we emit, we can read back.
    #[test]
    fn a_rendered_block_parses_back_into_the_same_task() {
        let original = view();
        let parsed = parse_document(&render_block(&original)).unwrap();

        assert_eq!(parsed.tasks.len(), 1);
        let task = &parsed.tasks[0];

        assert_eq!(task.id, Some(12));
        assert_eq!(task.title, "Replace exhaust fan");
        assert_eq!(task.room.as_deref(), Some("hall bath"));
        assert_eq!(task.skill_level, Some(3));
        assert_eq!(task.impact, Some(4));
        assert_eq!(task.diy_minutes, Some(180));
        assert_eq!(task.diy_cost_cents, Some(14_500));
        assert_eq!(task.contractor_cost_low_cents, Some(45_000));
        assert_eq!(task.contractor_cost_high_cents, Some(70_000));
        assert_eq!(task.permit_required, Some(false));
        assert_eq!(task.bundles, vec!["hall-bath-ceiling-open"]);
        assert_eq!(task.notes.as_deref(), Some("Existing duct is 3 in."));

        assert_eq!(task.materials.len(), 1);
        assert_eq!(task.materials[0].unit_cost_cents, Some(11_800));
        assert_eq!(task.materials[0].vendor.as_deref(), Some("Home Depot"));

        assert_eq!(task.steps.len(), 1);
        assert_eq!(task.steps[0].minutes, Some(10));
        assert_eq!(task.steps[0].skill_level, Some(1));
        assert_eq!(task.steps[0].warning.as_deref(), Some("Verify dead first."));
    }

    #[test]
    fn missing_estimates_are_marked_unknown_not_omitted() {
        let mut view = view();
        view.task.diy_minutes = None;
        view.task.contractor_cost_low_cents = None;
        view.task.contractor_cost_high_cents = None;

        let block = render_block(&view);
        assert!(block.contains("diy_minutes: unknown"));
        assert!(block.contains("contractor_cost: unknown"));

        // `unknown` must not come back as a bogus zero.
        let parsed = parse_document(&block).unwrap();
        assert_eq!(parsed.tasks[0].diy_minutes, None);
        assert_eq!(parsed.tasks[0].contractor_cost_low_cents, None);
    }

    /// An AI that echoes an empty block back unchanged must not create a
    /// material named "none yet" or a bundle named "none".
    #[test]
    fn placeholder_sections_do_not_import_as_rows() {
        let mut view = view();
        view.materials.clear();
        view.steps.clear();
        view.bundles.clear();

        let parsed = parse_document(&render_block(&view)).unwrap();
        assert!(parsed.tasks[0].materials.is_empty());
        assert!(parsed.tasks[0].steps.is_empty());
        assert!(parsed.tasks[0].bundles.is_empty());
    }

    fn tool(name: &str, brand: Option<&str>, quantity: i32) -> Tool {
        Tool {
            id: 1,
            name: name.into(),
            brand: brand.map(Into::into),
            model_number: None,
            serial_number: None,
            category: None,
            platform: Some("Makita 18V LXT".into()),
            storage_location: None,
            purchase_date: None,
            purchase_price_cents: None,
            quantity,
            notes: None,
            created_at: ts(),
            updated_at: ts(),
        }
    }

    #[test]
    fn a_prompt_carries_the_goal_the_data_and_the_rules() {
        let prompt = build(PromptGoal::Estimate, &[view()], &[], &[], None).unwrap();

        assert!(prompt.contains("contractor_cost"), "goal instruction missing");
        assert!(prompt.contains("Replace exhaust fan"), "task data missing");
        assert!(prompt.contains("## How to reply"), "format rules missing");
    }

    /// The point of the goal: the steps already on the task go in, so the reply
    /// expands them instead of writing a fresh shallow list.
    #[test]
    fn a_walkthrough_prompt_carries_the_existing_steps_and_asks_for_depth() {
        let prompt = build(PromptGoal::Walkthrough, &[view()], &[], &[], None).unwrap();

        assert!(prompt.contains("Kill the breaker."), "existing steps missing");
        assert!(prompt.contains("One action per step"));
    }

    /// Without this the AI keeps telling you to buy a drill you already own.
    #[test]
    fn a_prompt_lists_what_i_already_own() {
        let owned = [tool("Oscillating multi-tool", Some("Makita"), 1), tool("Bar clamp", None, 4)];
        let prompt = build(PromptGoal::Materials, &[view()], &[], &owned, None).unwrap();

        assert!(prompt.contains("## Tools and materials I already own"));
        assert!(prompt.contains("- Oscillating multi-tool (Makita, Makita 18V LXT)"));
        assert!(prompt.contains("- Bar clamp (Makita 18V LXT) ×4"), "counts should carry");
        assert!(prompt.contains("Don't have me buy these again"));
    }

    /// An empty library shouldn't leave a bare heading the AI has to interpret.
    #[test]
    fn an_empty_tool_library_adds_no_section() {
        let prompt = build(PromptGoal::Materials, &[view()], &[], &[], None).unwrap();
        assert!(!prompt.contains("## Tools and materials I already own"));
    }

    #[test]
    fn building_a_prompt_with_no_tasks_is_an_error() {
        assert!(build(PromptGoal::Steps, &[], &[], &[], None).is_err());
        // Except when the point is to invent tasks.
        assert!(build(PromptGoal::Brainstorm, &[], &[], &[], None).is_ok());
    }
}
