//! Server-rendered HTML for the Amalgam account portal.
//!
//! The portal works without JavaScript, uses the Amalgam palette, and keeps
//! every form on the same origin.

use crate::store::TokenInfo;

const STYLE: &str = r#"
:root { color-scheme: dark; }
* { box-sizing: border-box; }
body { margin: 0; background: #07111D; color: #F4EFE4; font: 17px/1.55 system-ui, -apple-system, "Segoe UI", sans-serif; }
a { color: #6AF1DF; }
a:hover, a:focus { color: #FFC857; }
a:focus-visible, button:focus-visible, input:focus-visible { outline: 3px solid #FFC857; outline-offset: 2px; }
header, main, footer { max-width: 44rem; margin: 0 auto; padding: 0 1rem; }
header { padding-top: 1.5rem; }
header a { color: #F4EFE4; font-weight: 700; text-decoration: none; letter-spacing: 0.02em; }
main { padding-top: 1rem; padding-bottom: 2rem; }
footer { padding-bottom: 2rem; color: #9DB0C0; font-size: 0.9rem; border-top: 1px solid #1F3B52; padding-top: 1rem; }
h1 { font-size: 1.7rem; line-height: 1.2; margin: 0.5rem 0 1rem; }
h2 { font-size: 1.2rem; margin: 0 0 0.5rem; }
section { background: #0F2638; border: 1px solid #1F3B52; border-radius: 8px; padding: 1.1rem 1.2rem; margin: 1rem 0; }
label { display: block; margin: 0.8rem 0 0.25rem; font-weight: 600; }
input[type="text"], input[type="password"] { width: 100%; padding: 0.55rem 0.65rem; background: #0C1A28; color: #F4EFE4; border: 1px solid #3E5F76; border-radius: 6px; font: inherit; }
input[type="checkbox"] { width: 1.1rem; height: 1.1rem; accent-color: #2ED9C8; }
button { margin-top: 1rem; padding: 0.55rem 1.1rem; background: #2ED9C8; color: #07111D; border: 0; border-radius: 6px; font: inherit; font-weight: 700; cursor: pointer; }
button:hover { background: #6AF1DF; }
button.secondary { background: #1F3B52; color: #F4EFE4; }
button.secondary:hover { background: #2A4D68; }
button.danger { background: #E5674C; color: #07111D; }
.notice, .error { border-radius: 6px; padding: 0.7rem 0.9rem; margin: 0.8rem 0; }
.notice { background: #173A40; border: 1px solid #2ED9C8; color: #F4EFE4; }
.error { background: #3A1B16; border: 1px solid #E5674C; color: #FFD9CF; }
.hint { color: #9DB0C0; font-size: 0.9rem; }
.facts { display: grid; grid-template-columns: max-content 1fr; gap: 0.25rem 1rem; margin: 0.5rem 0 1rem; }
.facts dt { color: #9DB0C0; }
.facts dd { margin: 0; overflow-wrap: anywhere; }
table { width: 100%; border-collapse: collapse; margin: 0.5rem 0; }
th, td { text-align: left; padding: 0.35rem 0.5rem; border-bottom: 1px solid #1F3B52; }
th { color: #9DB0C0; font-weight: 600; }
.check { display: flex; gap: 0.5rem; align-items: flex-start; margin-top: 0.8rem; font-weight: 400; }
.logout { margin-top: 1rem; }
"#;

/// Escape text for use in HTML element content and double-quoted attributes.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Map an allowlisted notice key from the query string to display text.
pub fn notice_message(notice: Option<&str>) -> Option<&'static str> {
    match notice {
        Some("password") => Some("Your password was changed. Other devices were signed out."),
        Some("revoked") => Some("All game sessions were signed out."),
        Some("deleted") => Some("Your account was deleted."),
        _ => None,
    }
}

fn format_time(timestamp: i64) -> String {
    chrono::DateTime::from_timestamp(timestamp, 0)
        .map(|time| time.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

fn messages(error: Option<&str>, notice: Option<&str>) -> String {
    let mut out = String::new();
    if let Some(notice) = notice {
        out.push_str(&format!(
            "<p class=\"notice\" role=\"status\">{}</p>\n",
            escape_html(notice)
        ));
    }
    if let Some(error) = error {
        out.push_str(&format!(
            "<p class=\"error\" role=\"alert\">{}</p>\n",
            escape_html(error)
        ));
    }
    out
}

fn layout(title: &str, body: &str) -> String {
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex">
<title>{title} - Amalgam Accounts</title>
<style>{STYLE}</style>
</head>
<body>
<header><a href="/account/">Amalgam Accounts</a></header>
<main>
{body}
</main>
<footer>
<p>Amalgam: The Shattered Realms is an independent community rebrand of Veloren. Code is licensed under GPL-3.0-or-later.</p>
</footer>
</body>
</html>
"#,
        title = escape_html(title),
        body = body,
    )
}

/// Sign-in page.
pub fn login_page(error: Option<&str>, notice: Option<&str>, registration_open: bool) -> String {
    let register_link = if registration_open {
        "<p><a href=\"/account/register\">Create an account</a></p>"
    } else {
        "<p class=\"hint\">New account registration is closed on this service.</p>"
    };
    let body = format!(
        r#"<h1>Sign in</h1>
{messages}
<form method="post" action="/account/login">
<label for="username">Username</label>
<input id="username" name="username" type="text" autocomplete="username" required maxlength="32" autocapitalize="none" spellcheck="false">
<label for="password">Password</label>
<input id="password" name="password" type="password" autocomplete="current-password" required maxlength="128">
<button type="submit">Sign in</button>
</form>
{register_link}
<p class="hint">This account works for the Amalgam game client. Use the same username and password in the game's login prompt.</p>"#,
        messages = messages(error, notice),
        register_link = register_link,
    );
    layout("Sign in", &body)
}

/// Account creation page.
pub fn register_page(error: Option<&str>, registration_open: bool) -> String {
    if !registration_open {
        let body = format!(
            "<h1>Registration is closed</h1>\n{}\n<p>New accounts are closed on this service. Ask \
             the operator of your server for help.</p>\n<p><a href=\"/account/login\">Back to \
             sign in</a></p>",
            messages(error, None)
        );
        return layout("Registration is closed", &body);
    }
    let body = format!(
        r#"<h1>Create an account</h1>
{messages}
<form method="post" action="/account/register">
<label for="username">Username</label>
<input id="username" name="username" type="text" autocomplete="username" required minlength="3" maxlength="32" autocapitalize="none" spellcheck="false" aria-describedby="username-hint">
<p class="hint" id="username-hint">3 to 32 characters: letters, digits, '_' or '-'. It must start with a letter or digit.</p>
<label for="password">Password</label>
<input id="password" name="password" type="password" autocomplete="new-password" required minlength="8" maxlength="128" aria-describedby="password-hint">
<p class="hint" id="password-hint">At least 8 characters. Use a password you do not use anywhere else.</p>
<label for="confirm">Confirm password</label>
<input id="confirm" name="confirm" type="password" autocomplete="new-password" required minlength="8" maxlength="128">
<button type="submit">Create account</button>
</form>
<p><a href="/account/login">Already have an account? Sign in</a></p>"#,
        messages = messages(error, None),
    );
    layout("Create an account", &body)
}

/// Signed-in account overview page.
pub fn account_page(
    username: &str,
    uuid: &str,
    csrf: &str,
    tokens: &[TokenInfo],
    notice: Option<&str>,
    error: Option<&str>,
) -> String {
    let csrf = escape_html(csrf);
    let sessions = if tokens.is_empty() {
        "<p>No active game sessions.</p>".to_string()
    } else {
        let mut rows = String::new();
        for token in tokens {
            rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td></tr>\n",
                format_time(token.created_at),
                format_time(token.expires_at)
            ));
        }
        format!(
            "<div class=\"table-wrap\"><table>\n<thead><tr><th scope=\"col\">Signed in</th><th \
             scope=\"col\">Valid \
             until</th></tr></thead>\n<tbody>\n{rows}</tbody>\n</table></div>\n<form \
             method=\"post\" action=\"/account/sessions/revoke-all\">\n<input type=\"hidden\" \
             name=\"csrf\" value=\"{csrf}\">\n<button type=\"submit\" class=\"secondary\">Sign \
             out all game sessions</button>\n</form>"
        )
    };
    let body = format!(
        r#"<h1>Your account</h1>
{messages}
<dl class="facts">
<dt>Username</dt><dd>{username}</dd>
<dt>Account ID</dt><dd><code>{uuid}</code></dd>
</dl>
<section>
<h2>Game sessions</h2>
<p>These are active logins for the game client. Signing them out here does not sign you out of this website.</p>
{sessions}
</section>
<section>
<h2>Change password</h2>
<form method="post" action="/account/password">
<input type="hidden" name="csrf" value="{csrf}">
<label for="current_password">Current password</label>
<input id="current_password" name="current_password" type="password" autocomplete="current-password" required maxlength="128">
<label for="new_password">New password</label>
<input id="new_password" name="new_password" type="password" autocomplete="new-password" required minlength="8" maxlength="128">
<label for="confirm_password">Confirm new password</label>
<input id="confirm_password" name="confirm_password" type="password" autocomplete="new-password" required minlength="8" maxlength="128">
<p class="hint">Changing your password signs out the game client and every other browser.</p>
<button type="submit">Change password</button>
</form>
</section>
<section>
<h2>Delete account</h2>
<p>This deletes your Amalgam account and signs you out everywhere. Characters saved on game servers stay with those servers.</p>
<form method="post" action="/account/delete">
<input type="hidden" name="csrf" value="{csrf}">
<label for="delete_password">Current password</label>
<input id="delete_password" name="current_password" type="password" autocomplete="current-password" required maxlength="128">
<label class="check" for="confirm">
<input id="confirm" name="confirm" type="checkbox" value="yes" required>
<span>I understand that deleting my account cannot be undone.</span>
</label>
<button type="submit" class="danger">Delete account</button>
</form>
</section>
<form method="post" action="/account/logout" class="logout">
<input type="hidden" name="csrf" value="{csrf}">
<button type="submit" class="secondary">Sign out of this browser</button>
</form>"#,
        messages = messages(error, notice),
        username = escape_html(username),
        uuid = escape_html(uuid),
        sessions = sessions,
        csrf = csrf,
    );
    layout("Your account", &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markup() {
        assert_eq!(
            escape_html(r#"<a href="x">&'"#),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
    }

    #[test]
    fn pages_escape_user_text_and_include_csrf() {
        let page = account_page(
            "<script>alert(1)</script>",
            "00000000-0000-0000-0000-000000000000",
            "csrf-token",
            &[],
            None,
            Some("bad <b>"),
        );
        assert!(!page.contains("<script>alert(1)</script>"));
        assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(page.contains("bad &lt;b&gt;"));
        assert!(page.contains("name=\"csrf\" value=\"csrf-token\""));
        assert!(page.contains("action=\"/account/delete\""));
    }

    #[test]
    fn registration_closed_page_has_no_form() {
        let page = register_page(None, false);
        assert!(page.contains("Registration is closed"));
        assert!(!page.contains("<form"));
    }
}
