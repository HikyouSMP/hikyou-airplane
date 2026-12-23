//! Group invites (v2 MVP).
//!
//! An invite is content-addressed: its ID is the SHA-256 of its JSON bytes. Links are
//! `https://hikyou.net/invite/<id>#<base64url json>` so chat apps such as Discord show them as
//! clickable links. Until the link service exists, the invite travels in the fragment, which
//! browsers never send to the server; the hikyou.net page will hand it to the launcher.
//! Links are untrusted input.
use crate::core::paths::LauncherPaths;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const FORMAT: &str = "hikyou-invite/0";
/// Invite links are served by hikyou.net (Cloudflare). See docs/hikyou-groups-mvp.md.
pub const LINK_PREFIX: &str = "https://hikyou.net/invite/";
const MAX_LINK_CHARS: usize = 16 * 1024;
const MAX_JSON_BYTES: usize = 12 * 1024;
const MAX_MEMBERS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InviteGroup {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InviteWorld {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    /// Public join address once a relay exists. `None` means "not reachable from outside yet".
    pub address: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InviteMember {
    pub name: String,
    pub uuid: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Invite {
    pub format: String,
    pub group: InviteGroup,
    pub world: InviteWorld,
    pub inviter: Option<InviteMember>,
    pub members: Vec<InviteMember>,
    pub issued_at: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub id: String,
    pub url: String,
    pub invite: Invite,
}

pub fn from_protocol(uri: &str) -> Result<Link, String> {
    let body = uri
        .strip_prefix("hikyou-airplane://invite/")
        .ok_or("invite_link_invalid")?;
    let parsed = parse_link(&format!("{LINK_PREFIX}{body}"))?;
    if parsed.invite.world.address.is_some() {
        return Err("invite_link_invalid".into());
    }
    Ok(parsed)
}

pub fn id_of(invite: &Invite) -> Result<String, String> {
    let bytes = serde_json::to_vec(invite).map_err(|e| e.to_string())?;
    Ok(hex::encode(Sha256::digest(&bytes)))
}

pub fn validate(invite: &Invite) -> Result<(), String> {
    if invite.format != FORMAT {
        return Err("invite_unsupported_format".into());
    }
    uuid::Uuid::parse_str(&invite.group.id).map_err(|_| "invite_invalid_group")?;
    uuid::Uuid::parse_str(&invite.world.id).map_err(|_| "invite_invalid_world")?;
    crate::core::groups::clean_name(&invite.group.name)?;
    crate::core::groups::clean_name(&invite.world.name)?;
    crate::core::groups::validate_version(&invite.world.mc_version)?;
    if let Some(address) = &invite.world.address {
        validate_address(address)?;
    }
    if invite.members.len() > MAX_MEMBERS {
        return Err("invite_too_many_members".into());
    }
    for member in invite.members.iter().chain(invite.inviter.iter()) {
        crate::core::groups::validate_player_name(&member.name)?;
        if let Some(uuid) = &member.uuid {
            crate::core::groups::validate_uuid(uuid)?;
        }
    }
    chrono::DateTime::parse_from_rfc3339(&invite.issued_at).map_err(|_| "invite_invalid_time")?;
    Ok(())
}

/// Accepts `host:port` only: an ASCII hostname or IPv4 literal and a port in 1..=65535.
pub fn validate_address(address: &str) -> Result<(), String> {
    let invalid = || "invalid_address".to_string();
    let (host, port) = address.rsplit_once(':').ok_or_else(invalid)?;
    let port: u16 = port.parse().map_err(|_| invalid())?;
    if port == 0 || host.is_empty() || host.len() > 253 {
        return Err(invalid());
    }
    let labels_ok = host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    });
    if labels_ok { Ok(()) } else { Err(invalid()) }
}

pub fn to_link(invite: &Invite) -> Result<Link, String> {
    validate(invite)?;
    let json = serde_json::to_vec(invite).map_err(|e| e.to_string())?;
    if json.len() > MAX_JSON_BYTES {
        return Err("invite_too_large".into());
    }
    let id = hex::encode(Sha256::digest(&json));
    let url = format!("{LINK_PREFIX}{id}#{}", URL_SAFE_NO_PAD.encode(&json));
    Ok(Link {
        id,
        url,
        invite: invite.clone(),
    })
}

/// Reads an untrusted link. The canonical path (or legacy /i/) is accepted, so a look-alike
/// host cannot pose as an invite; the invite must be in the fragment and match the ID.
pub fn parse_link(link: &str) -> Result<Link, String> {
    let link = link.trim();
    if link.len() > MAX_LINK_CHARS {
        return Err("invite_link_too_long".into());
    }
    let (head, fragment) = link.split_once('#').ok_or("invite_link_missing_content")?;
    let (head, query) = head.split_once('?').unwrap_or((head, ""));
    let id = head
        .strip_prefix(LINK_PREFIX)
        .or_else(|| head.strip_prefix("https://hikyou.net/i/"))
        .ok_or("invite_link_invalid")?;
    if id.len() != 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err("invite_link_invalid".into());
    }
    let json = URL_SAFE_NO_PAD
        .decode(fragment.as_bytes())
        .map_err(|_| "invite_link_invalid")?;
    if json.len() > MAX_JSON_BYTES {
        return Err("invite_too_large".into());
    }
    if hex::encode(Sha256::digest(&json)) != id {
        return Err("invite_link_tampered".into());
    }
    let invite: Invite = serde_json::from_slice(&json).map_err(|_| "invite_link_invalid")?;
    validate(&invite)?;
    let mut seen = std::collections::HashSet::new();
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        let matches = match key.as_ref() {
            "world" => value == invite.world.name,
            "from" => invite
                .inviter
                .as_ref()
                .is_some_and(|person| value == person.name),
            "skin" => {
                value.len() == 650
                    && URL_SAFE_NO_PAD
                        .decode(value.as_bytes())
                        .is_ok_and(|b| b.len() == 487)
            }
            "lang" => matches!(value.as_ref(), "ja" | "en"),
            _ => false,
        };
        if !matches || !seen.insert(key) {
            return Err("invite_preview_mismatch".into());
        }
    }
    // The stored bytes must be exactly what this launcher would produce, so the ID is stable.
    if id_of(&invite)? != id {
        return Err("invite_link_not_canonical".into());
    }
    Ok(Link {
        id: id.to_string(),
        url: link.to_string(),
        invite,
    })
}

/// Keeps a record of issued invites. Idempotent; never overwrites different content.
pub fn record_issued(paths: &LauncherPaths, link: &Link) -> Result<(), String> {
    let dir = paths.state_dir().join("invites");
    std::fs::create_dir_all(&dir).map_err(|e| format!("invite_write_failed: {e}"))?;
    let path = dir.join(format!("{}.json", link.id));
    let bytes = serde_json::to_vec(&link.invite).map_err(|e| e.to_string())?;
    match std::fs::read(&path) {
        Ok(existing) if existing == bytes => Ok(()),
        Ok(_) => Err("invite_record_conflict".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            crate::core::atomic_file::write(&path, &bytes)
        }
        Err(error) => Err(format!("invite_write_failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn browser_handoff_is_canonical_and_never_sets_an_endpoint() -> Result<(), String> {
        let mut invite = sample();
        invite.world.address = None;
        let link = to_link(&invite)?;
        assert_eq!(
            parse_link(&link.url.replace("/invite/", "/i/"))?.id,
            link.id
        );
        let named = link.url.replace(
            '#',
            "?world=%E3%81%84%E3%81%A4%E3%82%82%E3%81%AE%E6%9D%91&from=Steve&lang=en#",
        );
        assert_eq!(parse_link(&named)?.id, link.id);
        assert!(parse_link(&named.replace("Steve", "Eve")).is_err());
        assert!(parse_link(&named.replace("lang=en", "lang=en&lang=ja")).is_err());
        let uri = link.url.replace(LINK_PREFIX, "hikyou-airplane://invite/");
        assert_eq!(from_protocol(&uri)?.url, link.url);
        assert!(from_protocol(&uri.replace("invite/", "invite.bad/")).is_err());
        assert!(from_protocol(&format!("{uri}x")).is_err());
        invite.world.address = Some("localhost:25565".into());
        assert!(
            from_protocol(
                &to_link(&invite)?
                    .url
                    .replace(LINK_PREFIX, "hikyou-airplane://invite/")
            )
            .is_err()
        );
        Ok(())
    }

    fn sample() -> Invite {
        Invite {
            format: FORMAT.into(),
            group: InviteGroup {
                id: uuid::Uuid::new_v4().to_string(),
                name: "友達".into(),
            },
            world: InviteWorld {
                id: uuid::Uuid::new_v4().to_string(),
                name: "いつもの村".into(),
                mc_version: "26.3".into(),
                address: Some("abcd.play.example:25565".into()),
            },
            inviter: Some(InviteMember {
                name: "Steve".into(),
                uuid: None,
            }),
            members: vec![InviteMember {
                name: "Alex".into(),
                uuid: None,
            }],
            issued_at: "2026-11-27T10:00:00Z".into(),
        }
    }

    #[test]
    fn link_round_trips_and_ids_match() -> TestResult {
        let link = to_link(&sample())?;
        assert!(link.url.starts_with(LINK_PREFIX));
        let parsed = parse_link(&link.url)?;
        assert_eq!(parsed.id, link.id);
        assert_eq!(parsed.invite, link.invite);
        for other in [
            "https://hikyou.example/i/",
            "hikyou://invite/",
            "http://hikyou.net/invite/",
        ] {
            let moved = link.url.replacen(LINK_PREFIX, other, 1);
            assert!(parse_link(&moved).is_err(), "{other}");
        }
        Ok(())
    }

    #[test]
    fn rejects_tampered_and_malformed_links() -> TestResult {
        let link = to_link(&sample())?;
        let (head, _) = link.url.split_once('#').ok_or("no fragment")?;
        let mut other = sample();
        other.world.name = "別の場所".into();
        let other_json = serde_json::to_vec(&other)?;
        let swapped = format!("{head}#{}", URL_SAFE_NO_PAD.encode(other_json));
        assert_eq!(
            parse_link(&swapped).err().as_deref(),
            Some("invite_link_tampered")
        );
        assert!(parse_link(head).is_err());
        assert!(parse_link("https://evil.example/x#abc").is_err());
        assert!(parse_link(&"a".repeat(MAX_LINK_CHARS + 1)).is_err());
        Ok(())
    }

    #[test]
    fn rejects_bad_content() -> TestResult {
        let mut bad = sample();
        bad.world.address = Some("evil.example:0".into());
        assert!(to_link(&bad).is_err());
        let mut bad = sample();
        bad.members[0].name = "no spaces".into();
        assert!(to_link(&bad).is_err());
        let mut bad = sample();
        bad.format = "other".into();
        assert!(to_link(&bad).is_err());
        Ok(())
    }

    #[test]
    fn address_rules() {
        assert!(validate_address("127.0.0.1:25565").is_ok());
        assert!(validate_address("a-b.example:1").is_ok());
        for bad in [
            "",
            "host",
            "host:",
            ":25565",
            "host:70000",
            "-a.example:1",
            "a..b:1",
            "a b:1",
            "[::1]:25565",
        ] {
            assert!(validate_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn record_is_idempotent() -> TestResult {
        let dir = tempfile::tempdir()?;
        let paths = LauncherPaths::new(dir.path().to_path_buf());
        let link = to_link(&sample())?;
        record_issued(&paths, &link)?;
        record_issued(&paths, &link)?;
        Ok(())
    }
}
