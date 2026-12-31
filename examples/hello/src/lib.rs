//! Hello DevOsd — example plugin (plugin model v2, host ABI 2.0.0).
//!
//! Demonstrates an HTTP request via `http_request`, a `secret` setting (stored in Windows
//! Credential Manager, read with `secret_get`), `string` + `select` settings, multi-section v2
//! output (`sections`), a dynamic `settingsSchema` and `nextRefreshSeconds`.

use devosd::{
    Context, Highlight, HttpRequest, Item, LogLevel, PluginOutput, Result, Section, SettingField,
    SettingType, Tone,
};

fn settings_schema() -> Vec<SettingField> {
    vec![
        SettingField::new("api_token", "GitHub API token", SettingType::Secret)
            .required()
            .with_description(
                "Personal access token; stored in Windows Credential Manager, never in config.json.",
            )
            .with_placeholder("ghp_..."),
        SettingField::new("username", "GitHub username", SettingType::String)
            .with_default("octocat")
            .with_description("User whose profile or repositories are shown.")
            .with_placeholder("e.g. octocat"),
        SettingField::new("view", "View", SettingType::Select)
            .with_default("profile")
            .with_description("What to display in the OSD sections.")
            .with_option("profile", "Profile summary")
            .with_option("repos", "Public repositories"),
        SettingField::new("account_details", "Account details", SettingType::Bool)
            .with_default(true)
            .with_description("Show the extra Account section in profile view (dynamic field)."),
    ]
}

fn encode_path_segment(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push('%');
            encoded.push(HEX[(byte >> 4) as usize] as char);
            encoded.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    encoded
}

#[devosd::plugin(
    id = "hello",
    name = "Hello DevOsd",
    description = "Example DevOsd plugin that fetches a GitHub profile or repository list using a secret API token.",
    author = "milanpasic92",
    license = "MIT",
    homepage = "https://github.com/milanpasic92/dev-osd-plugin-sdk",
    api_version = "^2.0.0",
    section(title = "Hello DevOsd", max_rows = 6),
    http = ["api.github.com"],
    settings = [
        secret(
            key = "api_token",
            label = "GitHub API token",
            required = true,
            description = "Personal access token; stored in Windows Credential Manager, never in config.json.",
            placeholder = "ghp_...",
        ),
        string(
            key = "username",
            label = "GitHub username",
            required = false,
            default = "octocat",
            description = "User whose profile or repositories are shown.",
            placeholder = "e.g. octocat",
        ),
        select(
            key = "view",
            label = "View",
            required = false,
            default = "profile",
            options = [
                ("profile", "Profile summary"),
                ("repos", "Public repositories"),
            ],
            description = "What to display in the OSD section.",
        ),
    ],
)]
fn fetch(ctx: &Context) -> Result<PluginOutput> {
    let username = ctx.string("username").unwrap_or("octocat");
    let view_mode = ctx.string("view").unwrap_or("profile");
    let token = ctx.secret_get("api_token");
    let encoded_username = encode_path_segment(username);

    let url = if view_mode == "repos" {
        format!("https://api.github.com/users/{encoded_username}/repos?per_page=5&sort=updated")
    } else {
        format!("https://api.github.com/users/{encoded_username}")
    };
    let mut request = HttpRequest::get(&url).header("User-Agent", "DevOsd-Hello-Plugin/2.0");
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }

    let response = match ctx.http_request(&request) {
        Ok(response) => response,
        Err(error) => {
            ctx.log(LogLevel::Warn, &format!("HTTP request failed: {error}"));
            return Ok(PluginOutput::from_error(format!("Request failed: {error}")));
        }
    };

    if !response.is_success() {
        return Ok(PluginOutput::from_error(format!(
            "GitHub API returned HTTP {}",
            response.status
        )));
    }

    let value = response.json()?;
    let sections = if view_mode == "repos" {
        let repos = value.as_array().cloned().unwrap_or_default();
        let mut section = Section::new("Repositories")
            .with_id("repos")
            .with_max_rows(5)
            .with_summary(
                format!(
                    "{username}: {} repositories (top {})",
                    repos.len(),
                    repos.len().min(5)
                ),
                Tone::Ok,
            );
        for (index, repo) in repos.iter().take(5).enumerate() {
            let name = repo
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("<unknown>");
            let stars = repo
                .get("stargazers_count")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let id = repo
                .get("id")
                .and_then(|v| v.as_u64())
                .map(|id| format!("repo-{id}"))
                .unwrap_or_else(|| format!("repo-{}", index + 1));
            section = section.with_item(
                Item::new(name)
                    .id(id)
                    .label(format!("{}", index + 1))
                    .value(format!("{stars} stars")),
            );
        }
        vec![section]
    } else {
        let login = value
            .get("login")
            .and_then(|v| v.as_str())
            .unwrap_or(username);
        let name = value.get("name").and_then(|v| v.as_str()).unwrap_or(login);
        let public_repos = value
            .get("public_repos")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let followers = value
            .get("followers")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let mut sections = vec![Section::new("Profile")
            .with_id("profile")
            .with_max_rows(4)
            .with_summary(format!("{name} (@{login})"), Tone::Ok)
            .with_item(
                Item::new("Public repositories")
                    .id("public-repos")
                    .label("REPOS")
                    .value(public_repos.to_string())
                    .highlight(if public_repos == 0 {
                        Highlight::Warn
                    } else {
                        Highlight::None
                    }),
            )
            .with_item(
                Item::new("Followers")
                    .id("followers")
                    .label("FOLLOWERS")
                    .value(followers.to_string()),
            )];
        if ctx.bool("account_details").unwrap_or(true) {
            let mut account = Section::new("Account")
                .with_id("account")
                .with_max_rows(4)
                .with_collapsed(true);
            if let Some(created) = value.get("created_at").and_then(|v| v.as_str()) {
                let date: String = created.chars().take(10).collect();
                account = account.with_item(Item::new("Member since").id("created").value(date));
            }
            if let Some(kind) = value.get("type").and_then(|v| v.as_str()) {
                account = account.with_item(Item::new("Account type").id("type").value(kind));
            }
            if let Some(location) = value
                .get("location")
                .and_then(|v| v.as_str())
                .filter(|location| !location.trim().is_empty())
            {
                account = account.with_item(
                    Item::new("Location").id("location").value(location.to_string()),
                );
            }
            sections.push(account);
        }
        sections
    };

    Ok(PluginOutput::from_sections(sections)
        .with_settings_schema(settings_schema())
        .with_next_refresh_seconds(60))
}

#[cfg(test)]
mod tests {
    use super::encode_path_segment;

    #[test]
    fn percent_encodes_username_as_url_path_segment() {
        assert_eq!(encode_path_segment("octocat"), "octocat");
        assert_eq!(encode_path_segment("John Doe"), "John%20Doe");
        assert_eq!(encode_path_segment("../x?y/z#f"), "..%2Fx%3Fy%2Fz%23f");
        assert_eq!(encode_path_segment("é"), "%C3%A9");
    }
}
