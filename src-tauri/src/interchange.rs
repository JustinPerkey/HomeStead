//! The paste-into-any-AI exchange format.
//!
//! Everything HomeStead hands to an AI, and everything it accepts back, is the
//! same block: a YAML-ish frontmatter header followed by `## Materials`,
//! `## Steps`, and `## Notes` sections.
//!
//! ````text
//! ```homestead
//! ---
//! type: task
//! id: 12
//! title: Replace hall bath exhaust fan
//! bundles: hall-bath-ceiling-open, attic-access
//! skill: 3
//! impact: 4
//! diy_minutes: 180
//! diy_cost: 145.00
//! contractor_cost: 450.00-700.00
//! ---
//!
//! ## Materials
//! - Panasonic FV-0511VQ1 | 1 each | $118.00 | Home Depot
//!
//! ## Steps
//! 1. (10m, skill 1) Kill the breaker. !! Verify dead before touching wire.
//! ```
//! ````
//!
//! Parsing is deliberately forgiving, because the text makes a round trip
//! through a chat window: unknown keys are ignored, prose outside the fenced
//! blocks is skipped, and any field can be omitted. The only hard requirement
//! is a title.

use crate::error::{Error, Result};

/// Frontmatter keys the parser understands. Anything else is ignored rather
/// than rejected, so a chattier AI response still imports.
const FENCE_TAG: &str = "homestead";

// ------------------------------------------------------------ data model

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedMaterial {
    pub name: String,
    pub spec: Option<String>,
    pub quantity: f64,
    pub unit: String,
    pub unit_cost_cents: Option<i32>,
    pub vendor: Option<String>,
    pub on_hand: bool,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedStep {
    pub instruction: String,
    pub minutes: Option<i32>,
    pub skill_level: Option<i32>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedTask {
    /// Present when the AI was editing a task that already exists locally.
    pub id: Option<i32>,
    /// Project name as written; resolved to an id (or created) on import.
    pub project: Option<String>,
    pub title: String,
    pub room: Option<String>,
    pub season: Option<String>,
    pub status: Option<String>,
    pub priority: Option<i32>,
    /// Bundle slugs this task can be done inside of.
    pub bundles: Vec<String>,
    pub skill_level: Option<i32>,
    pub impact: Option<i32>,
    pub diy_minutes: Option<i32>,
    pub diy_cost_cents: Option<i32>,
    pub contractor_cost_low_cents: Option<i32>,
    pub contractor_cost_high_cents: Option<i32>,
    pub permit_required: Option<bool>,
    pub notes: Option<String>,
    pub materials: Vec<ParsedMaterial>,
    pub steps: Vec<ParsedStep>,
}

/// A `type: bundle` block: the access grouping itself, without its tasks.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedBundle {
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub room: Option<String>,
    pub preconditions: Option<String>,
    pub setup_minutes: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedDocument {
    pub tasks: Vec<ParsedTask>,
    pub bundles: Vec<ParsedBundle>,
    /// Blocks that could not be understood, with the reason, so the UI can show
    /// what was dropped instead of silently losing it.
    pub warnings: Vec<String>,
}

// --------------------------------------------------------------- parsing

/// Parse a whole pasted response. Returns an error only when nothing at all
/// was recognizable; partial failures land in `warnings`.
pub fn parse_document(text: &str) -> Result<ParsedDocument> {
    let mut doc = ParsedDocument::default();

    for (index, block) in split_blocks(text).into_iter().enumerate() {
        match parse_block(&block) {
            Ok(Parsed::Task(task)) => doc.tasks.push(task),
            Ok(Parsed::Bundle(bundle)) => doc.bundles.push(bundle),
            Ok(Parsed::Empty) => {}
            Err(err) => doc.warnings.push(format!("block {}: {err}", index + 1)),
        }
    }

    if doc.tasks.is_empty() && doc.bundles.is_empty() {
        let detail = if doc.warnings.is_empty() {
            "no HomeStead blocks found — expected a ```homestead fenced block \
             with a `---` frontmatter header"
                .to_string()
        } else {
            doc.warnings.join("; ")
        };
        return Err(Error::Invalid(detail));
    }

    Ok(doc)
}

enum Parsed {
    Task(ParsedTask),
    Bundle(ParsedBundle),
    Empty,
}

/// Pull out every ```homestead fenced block. If the paste has no fences at all
/// the whole thing is treated as one block — people strip formatting.
fn split_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<Vec<&str>> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        match &mut current {
            // Any closing fence ends the block; the tag is only checked on open.
            Some(lines) if trimmed.starts_with("```") => {
                blocks.push(lines.join("\n"));
                current = None;
            }
            Some(lines) => lines.push(line),
            None if is_open_fence(trimmed) => current = Some(Vec::new()),
            None => {}
        }
    }

    // Unterminated fence: keep what we got rather than dropping the last task.
    if let Some(lines) = current {
        blocks.push(lines.join("\n"));
    }
    if blocks.is_empty() && text.contains("---") {
        blocks.push(text.to_string());
    }
    blocks
}

fn is_open_fence(trimmed: &str) -> bool {
    trimmed
        .strip_prefix("```")
        .map(str::trim)
        .is_some_and(|tag| tag.eq_ignore_ascii_case(FENCE_TAG))
}

fn parse_block(block: &str) -> Result<Parsed> {
    let (frontmatter, body) = split_frontmatter(block)?;
    let fields = parse_frontmatter(frontmatter);

    if fields.is_empty() {
        return Ok(Parsed::Empty);
    }

    match field(&fields, "type").unwrap_or("task") {
        "bundle" | "access_bundle" => Ok(Parsed::Bundle(build_bundle(&fields)?)),
        "task" | "project" => Ok(Parsed::Task(build_task(&fields, body)?)),
        other => Err(Error::Invalid(format!(
            "unknown block type '{other}' (expected 'task' or 'bundle')"
        ))),
    }
}

/// Split `---` … `---` off the front. A block with no frontmatter fences is
/// accepted whole, so a bare header-less paste still parses.
fn split_frontmatter(block: &str) -> Result<(&str, &str)> {
    let block = block.trim_start_matches(['\u{feff}', '\n', '\r']);
    let rest = match block.trim_start().strip_prefix("---") {
        Some(rest) => rest.trim_start_matches(['\r', '\n']),
        None => return Ok((block, "")),
    };

    match find_closing_fence(rest) {
        Some((end, after)) => Ok((&rest[..end], after)),
        None => Err(Error::Invalid(
            "frontmatter opened with `---` but never closed".into(),
        )),
    }
}

/// Byte offset of the `---` line that closes the frontmatter, plus the body
/// that follows it.
fn find_closing_fence(rest: &str) -> Option<(usize, &str)> {
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return Some((offset, &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    None
}

type Fields = Vec<(String, String)>;

fn parse_frontmatter(text: &str) -> Fields {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (key, value) = line.split_once(':')?;
            let value = strip_inline_comment(value).trim().trim_matches('"').trim();
            Some((key.trim().to_ascii_lowercase().replace(' ', "_"), value.to_string()))
        })
        .collect()
}

/// Trailing ` # note` is a comment; a `#` with no leading space is not (hex
/// colors, `#3 socket`).
fn strip_inline_comment(value: &str) -> &str {
    match value.find(" #") {
        Some(idx) => &value[..idx],
        None => value,
    }
}

/// Placeholders the exporter writes for fields it wants filled in, plus the
/// ones an AI reaches for on its own. Reading any of them back as a value
/// would turn "I don't know" into a hard number.
const NOT_A_VALUE: [&str; 7] = ["null", "none", "n/a", "na", "unknown", "tbd", "-"];

fn field<'a>(fields: &'a Fields, key: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .filter(|v| {
            !v.is_empty() && !NOT_A_VALUE.iter().any(|blank| v.eq_ignore_ascii_case(blank))
        })
}

/// First key present out of `keys`, so `skill` and `skill_level` both work.
fn any_field<'a>(fields: &'a Fields, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|key| field(fields, key))
}

fn build_task(fields: &Fields, body: &str) -> Result<ParsedTask> {
    let title = any_field(fields, &["title", "task", "name"])
        .ok_or_else(|| Error::Invalid("block has no `title`".into()))?
        .to_string();

    let (low, high) = match any_field(fields, &["contractor_cost", "contractor"]) {
        Some(raw) => parse_money_range(raw),
        None => (
            any_field(fields, &["contractor_cost_low"]).and_then(parse_money),
            any_field(fields, &["contractor_cost_high"]).and_then(parse_money),
        ),
    };

    Ok(ParsedTask {
        id: any_field(fields, &["id", "task_id"]).and_then(|v| v.parse().ok()),
        project: any_field(fields, &["project", "project_name"]).map(str::to_string),
        title,
        room: field(fields, "room").map(str::to_string),
        season: field(fields, "season").map(str::to_string),
        status: field(fields, "status").map(|s| s.to_ascii_lowercase().replace(' ', "_")),
        priority: field(fields, "priority").and_then(|v| v.parse().ok()),
        bundles: any_field(fields, &["bundles", "bundle", "access_bundles"])
            .map(parse_slug_list)
            .unwrap_or_default(),
        skill_level: any_field(fields, &["skill", "skill_level"]).and_then(parse_scale),
        impact: field(fields, "impact").and_then(parse_scale),
        diy_minutes: any_field(fields, &["diy_minutes", "diy_time", "time"]).and_then(parse_minutes),
        diy_cost_cents: any_field(fields, &["diy_cost", "diy_price", "cost"]).and_then(parse_money),
        contractor_cost_low_cents: low,
        contractor_cost_high_cents: high,
        permit_required: any_field(fields, &["permit_required", "permit"]).and_then(parse_bool),
        notes: section(body, "notes").map(str::to_string),
        materials: section(body, "materials").map(parse_materials).unwrap_or_default(),
        steps: section(body, "steps").map(parse_steps).unwrap_or_default(),
    })
}

fn build_bundle(fields: &Fields) -> Result<ParsedBundle> {
    let name = any_field(fields, &["name", "bundle", "title"])
        .ok_or_else(|| Error::Invalid("bundle block has no `name`".into()))?
        .to_string();

    Ok(ParsedBundle {
        slug: field(fields, "slug").map_or_else(|| slugify(&name), str::to_string),
        name,
        description: field(fields, "description").map(str::to_string),
        room: field(fields, "room").map(str::to_string),
        preconditions: any_field(fields, &["preconditions", "precondition", "requires"])
            .map(str::to_string),
        setup_minutes: any_field(fields, &["setup_minutes", "setup", "teardown_minutes"])
            .and_then(parse_minutes),
    })
}

/// Text under `## <heading>`, up to the next `##` heading.
fn section<'a>(body: &'a str, heading: &str) -> Option<&'a str> {
    let mut start = None;
    let mut offset = 0;

    for line in body.split_inclusive('\n') {
        let trimmed = line.trim();
        let is_heading = trimmed.starts_with('#');
        match start {
            None if is_heading && heading_matches(trimmed, heading) => {
                start = Some(offset + line.len());
            }
            Some(begin) if is_heading => return Some(body[begin..offset].trim()),
            _ => {}
        }
        offset += line.len();
    }

    start.map(|begin| body[begin..].trim())
}

fn heading_matches(line: &str, heading: &str) -> bool {
    line.trim_start_matches('#')
        .trim()
        .trim_end_matches(':')
        .eq_ignore_ascii_case(heading)
}

/// `- name | 2 each | $12.50 | Home Depot | on hand: yes`
/// Only the name is required; the rest are positional and optional.
fn parse_materials(text: &str) -> Vec<ParsedMaterial> {
    text.lines()
        .filter_map(|line| {
            let line = strip_bullet(line)?;
            let mut parts = line.split('|').map(str::trim);
            let name = parts.next().filter(|n| !n.is_empty())?;

            let mut material = ParsedMaterial {
                name: name.to_string(),
                quantity: 1.0,
                unit: "each".into(),
                ..Default::default()
            };

            for part in parts {
                if let Some(rest) = strip_label(part, "on hand") {
                    material.on_hand = parse_bool(rest).unwrap_or(true);
                } else if let Some(rest) = strip_label(part, "spec") {
                    material.spec = Some(rest.to_string());
                } else if part.contains('$') {
                    // A currency marker is the only unambiguous price signal:
                    // a bare `2` in this column is a quantity, not $2.00.
                    material.unit_cost_cents = parse_money(part);
                } else if let Some((qty, unit)) = parse_quantity(part) {
                    material.quantity = qty;
                    material.unit = unit;
                } else if !part.is_empty() {
                    material.vendor = Some(part.to_string());
                }
            }

            Some(material)
        })
        .collect()
}

/// `1. (30m, skill 2) Do the thing. !! Watch out for the thing.`
fn parse_steps(text: &str) -> Vec<ParsedStep> {
    let mut steps: Vec<ParsedStep> = Vec::new();

    for line in text.lines() {
        let Some(rest) = strip_bullet(line) else {
            // A continuation line belongs to the step above it.
            let trimmed = line.trim();
            if let (Some(last), false) = (steps.last_mut(), trimmed.is_empty()) {
                last.instruction.push(' ');
                last.instruction.push_str(trimmed);
            }
            continue;
        };

        let (minutes, skill, rest) = parse_step_prefix(rest);
        let (instruction, warning) = match rest.split_once("!!") {
            Some((before, after)) => (before.trim(), Some(after.trim().to_string())),
            None => (rest, None),
        };

        if instruction.is_empty() {
            continue;
        }
        steps.push(ParsedStep {
            instruction: instruction.to_string(),
            minutes,
            skill_level: skill,
            warning: warning.filter(|w| !w.is_empty()),
        });
    }

    steps
}

/// Leading `(30m, skill 2)` annotation, in either order, both parts optional.
fn parse_step_prefix(text: &str) -> (Option<i32>, Option<i32>, &str) {
    let Some(rest) = text.strip_prefix('(') else {
        return (None, None, text);
    };
    let Some((inside, after)) = rest.split_once(')') else {
        return (None, None, text);
    };

    let mut minutes = None;
    let mut skill = None;
    for part in inside.split(',') {
        let part = part.trim();
        match strip_label(part, "skill") {
            Some(value) => skill = parse_scale(value),
            None => minutes = minutes.or_else(|| parse_minutes(part)),
        }
    }

    if minutes.is_none() && skill.is_none() {
        // Not an annotation after all — a step that just starts with a paren.
        return (None, None, text);
    }
    (minutes, skill, after.trim())
}

fn strip_bullet(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix(['-', '*', '+']) {
        return Some(rest.trim());
    }
    // `12.` / `12)` ordered-list markers.
    let digits: String = trimmed.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    trimmed[digits.len()..]
        .strip_prefix(['.', ')'])
        .map(str::trim)
}

/// `on hand: yes` -> `yes`. The separator may be `:`, `=`, or just a space, but
/// something has to end the label — otherwise a vendor named "Special Order"
/// would read as a `spec` field.
fn strip_label<'a>(text: &'a str, label: &str) -> Option<&'a str> {
    let head = text.get(..label.len())?;
    if !head.eq_ignore_ascii_case(label) {
        return None;
    }
    let rest = &text[label.len()..];
    let separator = rest.chars().next()?;
    if separator != ':' && separator != '=' && !separator.is_whitespace() {
        return None;
    }
    Some(rest.trim_start().trim_start_matches([':', '=']).trim())
}

// ------------------------------------------------------------- scalars

/// Money in any of `$1,234.56`, `1234.56`, `1234`, `~$450`. Returns cents.
pub fn parse_money(text: &str) -> Option<i32> {
    let cleaned: String = text
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if cleaned.is_empty() || !text.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    // Reject things that were never money, e.g. "2 each" already handled above.
    let dollars: f64 = cleaned.parse().ok()?;
    Some((dollars * 100.0).round() as i32)
}

/// `450-700`, `$450 to $700`, `450–700` (en dash). A single value fills both ends.
fn parse_money_range(text: &str) -> (Option<i32>, Option<i32>) {
    let normalized = text.replace('–', "-").replace(" to ", "-");
    // Skip a leading `-`, and don't split on the `-` inside `$1,200-`.
    let mut parts = normalized
        .split('-')
        .map(str::trim)
        .filter(|p| !p.is_empty());

    let low = parts.next().and_then(parse_money);
    let high = parts.next().and_then(parse_money).or(low);
    (low, high)
}

/// `90`, `90m`, `1.5h`, `2 hours`, `45 min`. Returns whole minutes.
pub fn parse_minutes(text: &str) -> Option<i32> {
    let lower = text.trim().to_ascii_lowercase();
    let number: String = lower
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let value: f64 = number.parse().ok()?;

    let unit = lower[number.len()..].trim();
    let minutes = if unit.starts_with('h') {
        value * 60.0
    } else if unit.starts_with('d') {
        // A work day, not 24 hours.
        value * 480.0
    } else {
        value
    };
    Some(minutes.round() as i32)
}

/// 1..=5 scales, clamped rather than rejected — an AI writing `skill: 7`
/// meant "the hardest one".
fn parse_scale(text: &str) -> Option<i32> {
    let digits: String = text
        .trim()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let value: i32 = digits.parse().ok()?;
    Some(value.clamp(1, 5))
}

fn parse_bool(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "yes" | "y" | "true" | "1" | "required" => Some(true),
        "no" | "n" | "false" | "0" | "none" | "not required" => Some(false),
        _ => None,
    }
}

/// `2 each`, `1.5 gal`, `3`. Rejected when the text looks like money so the
/// price arm wins.
fn parse_quantity(text: &str) -> Option<(f64, String)> {
    if text.contains('$') {
        return None;
    }
    let trimmed = text.trim();
    let number: String = trimmed
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let quantity: f64 = number.parse().ok()?;
    let unit = trimmed[number.len()..].trim();
    Some((
        quantity,
        if unit.is_empty() { "each".into() } else { unit.to_string() },
    ))
}

/// Lowercase, hyphenated, no runs: "Hall Bath — Ceiling Open" -> "hall-bath-ceiling-open".
pub fn slugify(text: &str) -> String {
    let mut slug = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_matches('-').to_string()
}

fn parse_slug_list(text: &str) -> Vec<String> {
    text.split([',', ';'])
        .map(|item| slugify(item.trim().trim_matches(['[', ']', '"'])))
        .filter(|slug| !slug.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
Sure, here is the plan you asked for!

```homestead
---
type: task
id: 12
project: Hall Bath Refresh
title: Replace exhaust fan
room: hall bath
bundles: hall-bath-ceiling-open, Attic Access
skill: 3
impact: 4
diy_minutes: 3h
diy_cost: $145.00
contractor_cost: $450 - $700
permit_required: no
---

## Materials
- Panasonic FV-0511VQ1 | 1 each | $118.00 | Home Depot
- 4 in duct clamp | 2 each | $3.25 | on hand: yes

## Steps
1. (10m, skill 1) Kill the breaker and verify dead. !! Test before touching wire.
2. (45m) Drop the old housing.
3. Reconnect the duct.

## Notes
Existing duct is 3 in; the new fan wants 4 in.
```

Let me know if you want me to price the contractor route.
"#;

    #[test]
    fn parses_a_task_out_of_chat_prose() {
        let doc = parse_document(SAMPLE).unwrap();
        assert!(doc.warnings.is_empty(), "warnings: {:?}", doc.warnings);
        assert_eq!(doc.tasks.len(), 1);

        let task = &doc.tasks[0];
        assert_eq!(task.id, Some(12));
        assert_eq!(task.title, "Replace exhaust fan");
        assert_eq!(task.project.as_deref(), Some("Hall Bath Refresh"));
        assert_eq!(task.skill_level, Some(3));
        assert_eq!(task.impact, Some(4));
        assert_eq!(task.diy_minutes, Some(180), "3h should become 180 minutes");
        assert_eq!(task.diy_cost_cents, Some(14_500));
        assert_eq!(task.contractor_cost_low_cents, Some(45_000));
        assert_eq!(task.contractor_cost_high_cents, Some(70_000));
        assert_eq!(task.permit_required, Some(false));
        assert_eq!(
            task.bundles,
            vec!["hall-bath-ceiling-open", "attic-access"],
            "bundle names should be slugified"
        );
        assert!(task.notes.as_deref().unwrap().starts_with("Existing duct"));
    }

    #[test]
    fn parses_material_lines() {
        let doc = parse_document(SAMPLE).unwrap();
        let materials = &doc.tasks[0].materials;
        assert_eq!(materials.len(), 2);

        assert_eq!(materials[0].name, "Panasonic FV-0511VQ1");
        assert_eq!(materials[0].quantity, 1.0);
        assert_eq!(materials[0].unit_cost_cents, Some(11_800));
        assert_eq!(materials[0].vendor.as_deref(), Some("Home Depot"));
        assert!(!materials[0].on_hand);

        assert_eq!(materials[1].quantity, 2.0);
        assert!(materials[1].on_hand, "`on hand: yes` should set the flag");
    }

    #[test]
    fn parses_steps_with_optional_annotations() {
        let doc = parse_document(SAMPLE).unwrap();
        let steps = &doc.tasks[0].steps;
        assert_eq!(steps.len(), 3);

        assert_eq!(steps[0].minutes, Some(10));
        assert_eq!(steps[0].skill_level, Some(1));
        assert_eq!(steps[0].instruction, "Kill the breaker and verify dead.");
        assert_eq!(steps[0].warning.as_deref(), Some("Test before touching wire."));

        assert_eq!(steps[1].minutes, Some(45));
        assert_eq!(steps[1].skill_level, None);

        assert_eq!(steps[2].minutes, None, "unannotated steps still import");
        assert_eq!(steps[2].instruction, "Reconnect the duct.");
    }

    #[test]
    fn parses_a_bundle_block() {
        let doc = parse_document(
            "```homestead\n---\ntype: bundle\nname: Hall Bath Ceiling Open\n\
             preconditions: drywall down, breaker off\nsetup: 45m\n---\n```",
        )
        .unwrap();

        assert_eq!(doc.bundles.len(), 1);
        assert_eq!(doc.bundles[0].slug, "hall-bath-ceiling-open");
        assert_eq!(doc.bundles[0].setup_minutes, Some(45));
    }

    #[test]
    fn accepts_a_block_with_no_fences() {
        let doc = parse_document("---\ntitle: Caulk the tub\nskill: 1\n---\n").unwrap();
        assert_eq!(doc.tasks[0].title, "Caulk the tub");
    }

    #[test]
    fn rejects_a_paste_with_nothing_in_it() {
        let err = parse_document("I don't know how to do that.").unwrap_err();
        assert!(matches!(err, Error::Invalid(_)));
    }

    #[test]
    fn reports_a_bad_block_without_losing_the_good_ones() {
        let doc = parse_document(
            "```homestead\n---\nskill: 2\n---\n```\n\
             ```homestead\n---\ntitle: Flush the water heater\n---\n```",
        )
        .unwrap();

        assert_eq!(doc.tasks.len(), 1);
        assert_eq!(doc.warnings.len(), 1);
        assert!(doc.warnings[0].contains("no `title`"), "{:?}", doc.warnings);
    }

    #[test]
    fn scales_are_clamped_not_rejected() {
        let doc = parse_document("---\ntitle: x\nskill: 9\nimpact: 0\n---").unwrap();
        assert_eq!(doc.tasks[0].skill_level, Some(5));
        assert_eq!(doc.tasks[0].impact, Some(1));
    }

    #[test]
    fn minutes_understand_hours_and_days() {
        assert_eq!(parse_minutes("90"), Some(90));
        assert_eq!(parse_minutes("1.5h"), Some(90));
        assert_eq!(parse_minutes("2 hours"), Some(120));
        assert_eq!(parse_minutes("1 day"), Some(480));
        assert_eq!(parse_minutes("soon"), None);
    }

    #[test]
    fn money_survives_currency_formatting() {
        assert_eq!(parse_money("$1,234.56"), Some(123_456));
        assert_eq!(parse_money("~$450"), Some(45_000));
        assert_eq!(parse_money("unknown"), None);
    }
}
