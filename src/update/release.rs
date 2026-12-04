//! rexia's newest release, read from its signed SHA256SUMS on GitHub, and the file in it
//! for this copy. GitHub's `releases/latest` never points at a prerelease.
use super::{
    Format, Kind,
    keys::{self, Verified},
};
use std::time::Duration;

/// Where releases are published. `$REXIA_UPDATE_URL` replaces it, for tests.
const RELEASES: &str = "https://github.com/hackrdotsh/rexia/releases";

/// The largest SHA256SUMS or signature rexia reads.
const SMALL_FILE: u64 = 64 * 1024;

fn releases() -> String {
    std::env::var("REXIA_UPDATE_URL").unwrap_or_else(|_| RELEASES.into())
}

/// A release whose SHA256SUMS is signed with rexia's key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// As in `0.2.0`.
    pub version: String,
    pub sums: String,
    pub signature: String,
}

/// The release file an update downloads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub sha256: String,
}

/// An agent that sends no more about this computer than a request has to. The User-Agent
/// is generic, so GitHub learns only the address a check comes from.
pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(std::env::var_os("REXIA_UPDATE_URL").is_none())
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .user_agent("rexia")
        .build()
        .new_agent()
}

fn small(url: &str) -> Result<String, String> {
    let mut response = agent().get(url).call().map_err(|error| describe(&error))?;
    response
        .body_mut()
        .with_config()
        .limit(SMALL_FILE)
        .read_to_string()
        .map_err(|error| describe(&error))
}

/// The newest release, once its signature checks out.
pub fn latest() -> Result<Release, String> {
    let base = format!("{}/latest/download", releases());
    let sums = small(&format!("{base}/SHA256SUMS"))?;
    let signature = small(&format!("{base}/SHA256SUMS.minisig"))?;
    let Verified { version, sums } = verify(&sums, &signature)?;
    Ok(Release {
        version,
        sums,
        signature,
    })
}

#[cfg(not(debug_assertions))]
fn verify(sums: &str, signature: &str) -> Result<Verified, String> {
    keys::verify(sums, signature)
}

/// Development builds also take `$REXIA_UPDATE_TEST_KEY`, to test against a release
/// signed with a throwaway key. Release builds never do.
#[cfg(debug_assertions)]
fn verify(sums: &str, signature: &str) -> Result<Verified, String> {
    keys::verify(sums, signature).or_else(|error| match std::env::var("REXIA_UPDATE_TEST_KEY") {
        Ok(key) => keys::verify_with(&[key.as_str()], sums, signature),
        Err(_) => Err(error),
    })
}

/// A plain `MAJOR.MINOR.PATCH` version. Prereleases never come from the latest release.
pub fn parse_version(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.split('.').map(|part| part.parse::<u64>().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// Whether `candidate` is newer than `current`.
pub fn newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

/// The name of `version`'s file for a package format on this architecture, as
/// packaging/build.sh names them.
pub fn package_name(format: Format, version: &str) -> String {
    let arch = std::env::consts::ARCH;
    match format {
        Format::Deb => {
            let arch = match arch {
                "x86_64" => "amd64",
                "aarch64" => "arm64",
                other => other,
            };
            format!("rexia_{version}-1_{arch}.deb")
        }
        Format::Rpm => format!("rexia-{version}-1.{arch}.rpm"),
        Format::Pacman => format!("rexia-{version}-1-{arch}.pkg.tar.zst"),
    }
}

pub fn appimage_name(version: &str) -> String {
    format!("rexia-{version}-{}.AppImage", std::env::consts::ARCH)
}

/// The SHA-256 that SHA256SUMS gives `name`, in lowercase hex. A name listed twice
/// counts as missing.
pub fn sum_of(sums: &str, name: &str) -> Option<String> {
    let mut found = sums.lines().filter_map(|line| {
        let (sum, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim_start().trim_start_matches('*');
        (file == name && sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| sum.to_ascii_lowercase())
    });
    let sum = found.next()?;
    found.next().is_none().then_some(sum)
}

impl Release {
    /// The file this copy of rexia updates from: the AppImage for an AppImage, the
    /// package for a package. Nix and other installs update some other way.
    pub fn asset(&self, kind: &Kind) -> Option<Asset> {
        let name = match kind {
            Kind::AppImage(_) => appimage_name(&self.version),
            Kind::Package(format) => package_name(*format, &self.version),
            Kind::Nix | Kind::Other => return None,
        };
        Some(Asset {
            sha256: sum_of(&self.sums, &name)?,
            url: format!("{}/download/v{}/{name}", releases(), self.version),
            name,
        })
    }
}

/// A short, readable reason for a failed request.
pub fn describe(error: &ureq::Error) -> String {
    match error {
        ureq::Error::StatusCode(403 | 429) => {
            "GitHub is limiting requests from this network. Try again later.".into()
        }
        ureq::Error::StatusCode(404) => "GitHub has no signed release to update from.".into(),
        ureq::Error::StatusCode(code) => format!("GitHub answered with error {code}."),
        ureq::Error::Timeout(_) => "The request timed out.".into(),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => {
            "Couldn't reach GitHub. Check the connection.".into()
        }
        ureq::Error::BodyExceedsLimit(_) => "GitHub sent a larger file than expected.".into(),
        ureq::Error::Io(error) => format!("The connection failed: {error}."),
        other => format!("The request failed: {other}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("0.2.0", "0.1.9"));
        assert!(newer("0.10.0", "0.9.0"));
        assert!(!newer("0.1.1", "0.1.1"));
        assert!(!newer("0.1.0", "0.1.1"));
        assert!(!newer("0.2.0-beta.1", "0.1.0"));
        assert_eq!(parse_version("1.2"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
    }

    #[test]
    fn checksum_lines_match_one_exact_name() {
        let a = "A".repeat(64);
        let b = "b".repeat(64);
        let sums = format!(
            "{a}  rexia_0.2.0-1_amd64.deb\n{b} *rexia-0.2.0-x86_64.AppImage\nshort  bad\n\
             {b}  twice\n{b}  twice\n"
        );
        assert_eq!(
            sum_of(&sums, "rexia_0.2.0-1_amd64.deb"),
            Some("a".repeat(64))
        );
        assert_eq!(sum_of(&sums, "rexia-0.2.0-x86_64.AppImage"), Some(b));
        assert_eq!(sum_of(&sums, "rexia_0.2.0-1_amd64"), None);
        assert_eq!(sum_of(&sums, "bad"), None);
        assert_eq!(sum_of(&sums, "twice"), None);
    }

    #[test]
    fn releases_name_their_files_like_build_sh() {
        if std::env::consts::ARCH != "x86_64" {
            return;
        }
        assert_eq!(
            package_name(Format::Deb, "0.2.0"),
            "rexia_0.2.0-1_amd64.deb"
        );
        assert_eq!(
            package_name(Format::Rpm, "0.2.0"),
            "rexia-0.2.0-1.x86_64.rpm"
        );
        assert_eq!(
            package_name(Format::Pacman, "0.2.0"),
            "rexia-0.2.0-1-x86_64.pkg.tar.zst"
        );
        assert_eq!(appimage_name("0.2.0"), "rexia-0.2.0-x86_64.AppImage");

        let release = Release {
            version: "0.2.0".into(),
            sums: include_str!("testdata/SHA256SUMS").into(),
            signature: String::new(),
        };
        let deb = release.asset(&Kind::Package(Format::Deb)).unwrap();
        assert_eq!(deb.sha256, "a".repeat(64));
        assert!(
            deb.url
                .ends_with("/download/v0.2.0/rexia_0.2.0-1_amd64.deb")
        );
        assert!(release.asset(&Kind::Package(Format::Rpm)).is_none());
        assert!(release.asset(&Kind::Nix).is_none());
    }
}
