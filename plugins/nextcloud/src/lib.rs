//! Nextcloud: the photos and videos in a folder on your Nextcloud, and in the folders inside it.
//! The videos are a row of their own, newest first, played in a player app; the photos are
//! pictures for the screensaver. Sign-in is a username and an app password, sent with each
//! request and with each picture and stream the TV asks for.
use lounge_plugin_sdk::{
    self as sdk, Action, HttpRequest, Item, ItemKind, Kind, Manifest, RefreshContext, RowSpec,
    RowStyle, SettingKind, SettingSpec, host, t,
};
use quick_xml::events::Event;
use std::collections::BTreeMap;

pub struct Nextcloud;

const SERVICE: &str = "Nextcloud";
const VIDEOS: &str = "videos";
/// How many files a search asks for, newest first.
const ASKED: usize = 300;
/// The most videos in the row and pictures for the screensaver.
const MOST_VIDEOS: usize = 40;
const MOST_PICTURES: usize = 150;

impl sdk::Plugin for Nextcloud {
    sdk::locales!();

    fn manifest() -> Manifest {
        Manifest {
            id: "tv.lounge.nextcloud".into(),
            name: "Nextcloud".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: t!(
                "The videos in a folder on your Nextcloud as a row, played in a player app such as VLC, and its photos as the screensaver."
            ),
            publisher_name: "Lounge".into(),
            kinds: vec![Kind::Content, Kind::Wallpaper],
            fetch_hosts: vec!["$server".into()],
            refresh_minutes: 60,
            rows: vec![RowSpec {
                id: VIDEOS.into(),
                title: t!("Videos on Nextcloud"),
                style: RowStyle::Landscape,
            }],
            settings: vec![
                SettingSpec {
                    key: "server".into(),
                    label: t!("Server address"),
                    kind: SettingKind::Url,
                    required: true,
                    help: Some(t!(
                        "Like https://cloud.example.com, or http://192.168.0.10/nextcloud"
                    )),
                    ..Default::default()
                },
                SettingSpec {
                    key: "user".into(),
                    label: t!("Username"),
                    kind: SettingKind::Text,
                    required: true,
                    ..Default::default()
                },
                SettingSpec {
                    key: "password".into(),
                    label: t!("Password"),
                    kind: SettingKind::Password,
                    required: true,
                    help: Some(t!(
                        "An app password, made in Nextcloud under Personal settings, then Security, then Devices & sessions."
                    )),
                    ..Default::default()
                },
                SettingSpec {
                    key: "folder".into(),
                    label: t!("Folder"),
                    kind: SettingKind::Text,
                    required: false,
                    default: Some("Photos".into()),
                    help: Some(t!(
                        "The folder to show, and the folders inside it, as in Photos or Media/Holidays. Left empty, all your files."
                    )),
                    ..Default::default()
                },
            ],
            homepage: Some("https://nextcloud.com".into()),
            self_signed_servers: true,
            ..Default::default()
        }
    }

    fn refresh(_ctx: &RefreshContext) -> Result<Vec<Item>, String> {
        let server = host::server_setting("server", &t!("Server address"))?;
        let user = host::required_setting("user", &t!("Username"))?
            .trim()
            .to_string();
        let password = host::required_secret("password", &t!("Password"))?;
        let folder = host::setting("folder").unwrap_or_default();
        let sign_in = format!(
            "Basic {}",
            sdk::base64_encode(format!("{user}:{password}").as_bytes())
        );
        let files = search(&server, &user, &folder, &sign_in)?;
        sdk::info!("{} files from {}", files.len(), sdk::redact_url(&server));
        Ok(items(&files, &server, &sign_in))
    }
}

sdk::export_plugin!(Nextcloud);

/// A file the search found.
#[derive(Clone, Debug, Default, PartialEq)]
struct File {
    /// Its address on the server, from the server's root, as in /remote.php/dav/files/ana/Photos/a.jpg.
    href: String,
    kind: String,
    id: String,
}

impl File {
    fn video(&self) -> bool {
        self.kind.starts_with("video/")
    }

    fn picture(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "image/jpeg" | "image/png" | "image/webp" | "image/heic" | "image/heif" | "image/gif"
        )
    }

    /// Its name without its folder or its ending, as in "Beach day".
    fn title(&self) -> String {
        let name = decode(
            self.href
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default(),
        );
        match name.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem.to_string(),
            _ => name,
        }
    }
}

/// The photos and videos in the folder and the folders inside it, newest first, through
/// Nextcloud's WebDAV search.
fn search(server: &str, user: &str, folder: &str, sign_in: &str) -> Result<Vec<File>, String> {
    let url = format!("{server}/remote.php/dav/");
    let folder = folder.trim().trim_matches('/');
    let scope = if folder.is_empty() {
        format!("/files/{}", encode_path(user))
    } else {
        format!("/files/{}/{}", encode_path(user), encode_path(folder))
    };
    let mut request = HttpRequest::get(&url)
        .header("Content-Type", "text/xml; charset=utf-8")
        .header("Authorization", sign_in);
    request.method = "SEARCH".into();
    request.body = Some(query(&scope));
    let response = sdk::fetch_from(SERVICE, &url, &request)?;
    match response.status {
        207 => {}
        401 => {
            return Err(t!(
                "Nextcloud turned down the username or app password. Check them in the plugin's settings."
            ));
        }
        404 => return Err(sdk::wrong_server(SERVICE, &url)),
        status => return Err(sdk::answered_error(SERVICE, &url, status)),
    }
    let files = files(&response.body);
    if files.is_empty() && !response.body.contains("multistatus") {
        return Err(sdk::unreadable(SERVICE, &url));
    }
    Ok(files)
}

/// The search: photos and videos under `scope`, newest first.
fn query(scope: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<d:searchrequest xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns">
 <d:basicsearch>
  <d:select><d:prop><d:getcontenttype/><d:getlastmodified/><oc:fileid/></d:prop></d:select>
  <d:from><d:scope><d:href>{}</d:href><d:depth>infinity</d:depth></d:scope></d:from>
  <d:where><d:or>
   <d:like><d:prop><d:getcontenttype/></d:prop><d:literal>image/%</d:literal></d:like>
   <d:like><d:prop><d:getcontenttype/></d:prop><d:literal>video/%</d:literal></d:like>
  </d:or></d:where>
  <d:orderby><d:order><d:prop><d:getlastmodified/></d:prop><d:descending/></d:order></d:orderby>
  <d:limit><d:nresults>{ASKED}</d:nresults></d:limit>
 </d:basicsearch>
</d:searchrequest>"#,
        escape(scope)
    )
}

/// The files in a WebDAV answer, in its order. A broken answer gives those read before the break.
fn files(xml: &str) -> Vec<File> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut files = Vec::new();
    let mut current: Option<File> = None;
    let mut tag = String::new();
    let mut text = String::new();
    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                tag = e.local_name().into_inner().to_string();
                text.clear();
                if tag == "response" {
                    current = Some(File::default());
                }
            }
            Ok(Event::Text(t)) => text.push_str(t.into_inner().as_ref()),
            Ok(Event::CData(c)) => text.push_str(c.into_inner().as_ref()),
            Ok(Event::GeneralRef(r)) => text.push_str(match r.into_inner().as_ref() {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                _ => "",
            }),
            Ok(Event::End(e)) => {
                let name = e.local_name().into_inner().to_string();
                if let Some(file) = current.as_mut() {
                    match name.as_str() {
                        "href" => file.href = text.trim().to_string(),
                        "getcontenttype" => {
                            file.kind = text
                                .trim()
                                .split(';')
                                .next()
                                .unwrap_or_default()
                                .trim()
                                .to_lowercase()
                        }
                        "fileid" => file.id = text.trim().to_string(),
                        _ => {}
                    }
                }
                if name == "response"
                    && let Some(file) = current
                        .take()
                        .filter(|f| !f.href.is_empty() && !f.id.is_empty())
                {
                    files.push(file);
                }
                tag.clear();
                text.clear();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    files
}

/// The row of videos and the pictures for the screensaver. Each carries the sign-in, for the
/// TV to send when it fetches the picture or the player the stream.
fn items(files: &[File], server: &str, sign_in: &str) -> Vec<Item> {
    let origin = origin(server);
    let headers: BTreeMap<String, String> =
        [("Authorization".to_string(), sign_in.to_string())].into();
    let preview = |file: &File, w: u32, h: u32| {
        format!(
            "{server}/index.php/core/preview?fileId={}&x={w}&y={h}&a=1&forceIcon=0",
            file.id
        )
    };
    let videos: Vec<&File> = files
        .iter()
        .filter(|f| f.video())
        .take(MOST_VIDEOS)
        .collect();
    let count = videos.len();
    let mut items: Vec<Item> = videos
        .into_iter()
        .enumerate()
        .map(|(i, file)| Item {
            id: format!("video:{}", file.id),
            title: file.title(),
            thumbnail: Some(preview(file, 640, 360)),
            picture_headers: headers.clone(),
            action: Action::play(format!("{origin}{}", file.href), file.title())
                .header("Authorization", sign_in),
            row: Some(VIDEOS.into()),
            weight: (count - i) as i32,
            ..Default::default()
        })
        .collect();
    items.extend(
        files
            .iter()
            .filter(|f| f.picture())
            .take(MOST_PICTURES)
            .map(|file| Item {
                id: format!("picture:{}", file.id),
                kind: ItemKind::Wallpaper,
                title: file.title(),
                thumbnail: Some(preview(file, 1920, 1080)),
                picture_headers: headers.clone(),
                ..Default::default()
            }),
    );
    items
}

/// The scheme, host and port of an address, as in https://cloud.example.com.
fn origin(server: &str) -> String {
    let after = server.find("://").map(|i| i + 3).unwrap_or(0);
    let end = server[after..]
        .find('/')
        .map(|i| after + i)
        .unwrap_or(server.len());
    server[..end].to_string()
}

/// A path for a URL, each part percent-encoded and the slashes kept.
fn encode_path(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b'@' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// A percent-encoded part of a path, read back.
fn decode(part: &str) -> String {
    let bytes = part.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdk::Plugin;
    use sdk::testing::Host;

    const SEARCH: &str = "https://cloud.example.com/nc/remote.php/dav/";

    fn response(href: &str, kind: &str, id: &str) -> String {
        format!(
            r#"<d:response><d:href>{href}</d:href><d:propstat><d:prop><d:getcontenttype>{kind}</d:getcontenttype><oc:fileid>{id}</oc:fileid></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"#
        )
    }

    fn multistatus(responses: &[String]) -> String {
        format!(
            r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:oc="http://owncloud.org/ns">{}</d:multistatus>"#,
            responses.concat()
        )
    }

    fn signed_in() -> Host {
        let tv = Host::of::<Nextcloud>();
        tv.set("server", "https://cloud.example.com/nc/")
            .set("user", "ana")
            .set("password", "app-pass")
            .set("folder", "/Media/Hols & Trips/");
        tv
    }

    fn refresh() -> Result<Vec<Item>, String> {
        Nextcloud::refresh(&RefreshContext::default())
    }

    #[test]
    fn videos_become_a_row_and_photos_the_screensaver() {
        let tv = signed_in();
        let answer = multistatus(&[
            response(
                "/nc/remote.php/dav/files/ana/Media/Hols%20%26%20Trips/Beach%20day.mp4",
                "video/mp4",
                "11",
            ),
            response(
                "/nc/remote.php/dav/files/ana/Media/Hols%20%26%20Trips/sunset.JPG",
                "image/jpeg",
                "12",
            ),
            response(
                "/nc/remote.php/dav/files/ana/Media/Hols%20%26%20Trips/scan.svg",
                "image/svg+xml",
                "13",
            ),
            response(
                "/nc/remote.php/dav/files/ana/Media/Hols%20%26%20Trips/Older.mkv",
                "video/x-matroska",
                "14",
            ),
        ]);
        tv.answer_with(
            "SEARCH",
            SEARCH,
            sdk::HttpResponse {
                status: 207,
                body: answer,
                ..Default::default()
            },
        );
        let items = refresh().unwrap();
        let sign_in = format!("Basic {}", sdk::base64_encode(b"ana:app-pass"));
        let video = &items[0];
        assert_eq!(
            (
                video.id.as_str(),
                video.title.as_str(),
                video.row.as_deref()
            ),
            ("video:11", "Beach day", Some(VIDEOS))
        );
        assert_eq!(
            video.action.play.as_deref(),
            Some(
                "https://cloud.example.com/nc/remote.php/dav/files/ana/Media/Hols%20%26%20Trips/Beach%20day.mp4"
            )
        );
        assert_eq!(video.action.headers.get("Authorization"), Some(&sign_in));
        assert_eq!(
            video.thumbnail.as_deref(),
            Some(
                "https://cloud.example.com/nc/index.php/core/preview?fileId=11&x=640&y=360&a=1&forceIcon=0"
            )
        );
        assert_eq!(video.picture_headers.get("Authorization"), Some(&sign_in));
        assert!(items[0].weight > items[1].weight && items[1].id == "video:14");
        let pictures: Vec<&Item> = items
            .iter()
            .filter(|i| i.kind == ItemKind::Wallpaper)
            .collect();
        assert_eq!(pictures.len(), 1);
        assert_eq!(
            (pictures[0].title.as_str(), pictures[0].row.as_deref()),
            ("sunset", None)
        );
        // The search went to the folder named, as WebDAV wants it written.
        let sent = &tv.requests()[0];
        assert_eq!(
            (sent.method.as_str(), sent.headers.get("Authorization")),
            ("SEARCH", Some(&sign_in))
        );
        assert!(
            sent.body
                .as_deref()
                .unwrap()
                .contains("<d:href>/files/ana/Media/Hols%20%26%20Trips</d:href>")
        );
    }

    #[test]
    fn a_wrong_password_is_said_plainly() {
        let tv = signed_in();
        tv.answer_with(
            "SEARCH",
            SEARCH,
            sdk::HttpResponse {
                status: 401,
                ..Default::default()
            },
        );
        assert!(
            refresh()
                .unwrap_err()
                .contains("turned down the username or app password")
        );
    }

    #[test]
    fn an_empty_folder_is_an_empty_row_and_a_page_that_is_not_webdav_is_unreadable() {
        let tv = signed_in();
        tv.answer_with(
            "SEARCH",
            SEARCH,
            sdk::HttpResponse {
                status: 207,
                body: multistatus(&[]),
                ..Default::default()
            },
        );
        assert!(refresh().unwrap().is_empty());
        drop(tv);
        let tv = signed_in();
        tv.answer_with(
            "SEARCH",
            SEARCH,
            sdk::HttpResponse {
                status: 207,
                body: "<html>".into(),
                ..Default::default()
            },
        );
        assert!(refresh().is_err());
    }

    #[test]
    fn names_and_addresses_are_read_and_written_carefully() {
        assert_eq!(
            origin("http://192.168.0.10:8080/nextcloud"),
            "http://192.168.0.10:8080"
        );
        assert_eq!(
            origin("https://cloud.example.com"),
            "https://cloud.example.com"
        );
        assert_eq!(decode("Caf%C3%A9%20%25"), "Café %");
        assert_eq!(decode("100%"), "100%");
        assert_eq!(
            File {
                href: "/d/x/.hidden".into(),
                ..Default::default()
            }
            .title(),
            ".hidden"
        );
        assert_eq!(encode_path("ana@home/A B"), "ana@home/A%20B");
    }

    #[test]
    fn the_manifest_is_sound() {
        Nextcloud::manifest().validate().unwrap();
    }
}
