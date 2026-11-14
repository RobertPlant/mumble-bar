const MICROPHONE: char = '\u{f130}';
const TALKING_COLOUR: &str = "#50fa7b";

pub struct Member {
    pub name: String,
    pub is_talking: bool,
}

/// What goes in status.json: the Pango `text` for bars that take it as is, plus the channel and
/// members for anything that wants to draw its own
#[must_use]
pub fn status(channel: &str, members: &[Member]) -> serde_json::Value {
    let sorted = sort(members);
    let names: Vec<String> = sorted.iter().map(|member| render_member(member)).collect();
    let listed: Vec<serde_json::Value> = sorted
        .iter()
        .map(|member| serde_json::json!({ "name": member.name, "talking": member.is_talking }))
        .collect();
    serde_json::json!({
        "text": format!("{MICROPHONE} {}: {}", escape(channel), names.join(" ")),
        "channel": channel,
        "members": listed,
    })
}

/// Disconnected: an empty `text` hides the block
#[must_use]
pub fn empty() -> serde_json::Value {
    serde_json::json!({ "text": "", "channel": null, "members": [] })
}

fn sort(members: &[Member]) -> Vec<&Member> {
    let mut sorted: Vec<&Member> = members.iter().collect();
    sorted.sort_by_key(|member| member.name.to_lowercase());
    sorted
}

fn render_member(member: &Member) -> String {
    let name = escape(&member.name);
    match member.is_talking {
        true => format!("<span foreground='{TALKING_COLOUR}'>{name}</span>"),
        false => name,
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn member(name: &str, is_talking: bool) -> Member {
        Member {
            name: name.to_string(),
            is_talking,
        }
    }

    #[test]
    fn test_colours_whoever_is_talking() {
        let members = [member("Carol", false), member("Alice", true)];
        assert_eq!(
            status("Borderlands", &members)["text"],
            "\u{f130} Borderlands: <span foreground='#50fa7b'>Alice</span> Carol"
        );
    }

    #[test]
    fn test_sorts_names_ignoring_case() {
        let members = [
            member("bob", false),
            member("Alice", false),
            member("Carol", false),
        ];
        assert_eq!(
            status("Root", &members)["text"],
            "\u{f130} Root: Alice bob Carol"
        );
    }

    #[test]
    fn test_escapes_markup_in_names() {
        let members = [member("<b>Tom & Jerry</b>", false)];
        assert_eq!(
            status("Root", &members)["text"],
            "\u{f130} Root: &lt;b&gt;Tom &amp; Jerry&lt;/b&gt;"
        );
    }

    #[test]
    fn test_lists_members_with_plain_names() {
        let members = [member("Carol", false), member("<Alice>", true)];
        assert_eq!(
            status("Borderlands", &members)["members"],
            serde_json::json!([
                { "name": "<Alice>", "talking": true },
                { "name": "Carol", "talking": false },
            ])
        );
    }
}
