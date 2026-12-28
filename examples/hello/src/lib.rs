//! Hello DevOsd — example plugin (ABI v1).
//!
//! Demonstrates an HTTP request via `http_request`, a `secret` setting (stored in Windows
//! Credential Manager, read with `secret_get`), and `string` + `select` settings.

use devosd::{Context, HttpRequest, LogLevel, Result, Section, Severity};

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
    api_version = "^1.0.0",
    refresh_seconds = 60,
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
fn fetch(ctx: &Context) -> Result<Section> {
    let username = ctx.string("username").unwrap_or("octocat");
    let view = ctx.string("view").unwrap_or("profile");
    let token = ctx.secret_get("api_token");
    let encoded_username = encode_path_segment(username);

    let url = if view == "repos" {
        format!("https://api.github.com/users/{encoded_username}/repos?per_page=5&sort=updated")
    } else {
        format!("https://api.github.com/users/{encoded_username}")
    };
    let mut request = HttpRequest::get(&url).header("User-Agent", "DevOsd-Hello-Plugin/1.0");
    if let Some(token) = token {
        request = request.header("Authorization", format!("Bearer {token}"));
    }

    let response = match ctx.http_request(&request) {
        Ok(response) => response,
        Err(error) => {
            ctx.log(LogLevel::Warn, &format!("HTTP request failed: {error}"));
            return Ok(Section::from_error(format!("Request failed: {error}")));
        }
    };

    if !response.is_success() {
        return Ok(Section::from_error(format!(
            "GitHub API returned HTTP {}",
            response.status
        )));
    }

    let value = response.json()?;
    if view == "repos" {
        let repos = value.as_array().cloned().unwrap_or_default();
        let mut section = Section::new().with_summary(
            format!("{username}: {} repositories (top {})", repos.len(), repos.len().min(5)),
            Severity::Ok,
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
            section = section.with_row(
                format!("{}. {name} ({stars} stars)", index + 1),
                Severity::Neutral,
            );
        }
        Ok(section)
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
        Ok(Section::new()
            .with_summary(format!("{name} (@{login})"), Severity::Ok)
            .with_row(format!("Public repositories: {public_repos}"), Severity::Neutral)
            .with_row(format!("Followers: {followers}"), Severity::Neutral))
    }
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
