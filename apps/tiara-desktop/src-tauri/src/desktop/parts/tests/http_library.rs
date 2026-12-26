use super::{
    Asset, Catalogue, Fixture, Kind, Load, files,
    http::{Action, Library},
    placement,
};
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use tiara_circuit::device_catalogue::Symbol;

const TOKEN: &str = "synthetic-local-123";
const ROOT: &str = r#"{"categories":"https://other.invalid","parts":""}"#;
const CATEGORIES: &str = r#"[{"id":"Logic gates","name":"Logic/Gates"}]"#;
const PARTS: &str = r#"[{"id":"A1","name":"AND","fields":{"MPN":{"value":"LG42"}}}]"#;
const DETAILS: &str = r#"{"id":"A1","symbolIdStr":"chips:Gate","fields":{"manufacturer":{"value":"Factory"},"MPN":{"value":"LG42"},"footprint":{"value":"Sockets:DIP"},"Sim.Name":{"value":"FastGate"}},"exclude_from_bom":"true","exclude_from_sim":"no"}"#;

fn catalogue(listener: &TcpListener, ttl: u32) -> Result<(Catalogue, Arc<Library>), String> {
    let f = Fixture::new()?;
    let root = listener.local_addr().map_err(|e| e.to_string())?;
    let root = if ttl == 0 {
        format!("localhost:{}", root.port())
    } else {
        root.to_string()
    };
    let config = json!({"name":"Factory","meta":{"version":1.0},"source":{"type":"REST_API","api_version":"v1","token":TOKEN,
        "root_url":format!("http://{root}/stock"),"timeout_categories_seconds":ttl,"timeout_parts_seconds":ttl}});
    f.write("factory.kicad_httplib", &config.to_string())?;
    f.write("sym-lib-table",r#"(sym_lib_table (lib(name "Stock")(type "HTTP")(uri "${KIPRJMOD}/factory.kicad_httplib")))"#)?;
    let mut db = Catalogue::default();
    db.add(files::load(&f.0.join("sym-lib-table"), None)?)?;
    let Load::File(path, alias, Kind::Symbol) = db.source(0)? else {
        return Err("HTTP table".into());
    };
    db.add(files::load(&path, Some((&alias, Kind::Symbol)))?)?;
    let detail = db.detail(1)?;
    let wire = serde_json::to_string(&detail).map_err(|e| e.to_string())?;
    assert!(!wire.contains(TOKEN) && !wire.contains("token") && !wire.contains("endpoint"));
    assert_eq!(db.find(TOKEN, 0, false).total, 0);
    let Asset::Http(library) = detail.asset else {
        return Err("profile".into());
    };
    db.add(files::load(&f.0.join("chips.kicad_sym"), None)?)?;
    db.add(files::load(&f.0.join("Sockets.pretty"), None)?)?;
    Ok((db, library))
}

type Reply = (&'static str, &'static str, &'static str);

fn server(socket: TcpListener, script: Vec<Reply>) -> thread::JoinHandle<std::io::Result<()>> {
    thread::spawn(move || {
        socket.set_nonblocking(true)?;
        for (path, status, body) in script {
            let start = Instant::now();
            let mut client = loop {
                match socket.accept() {
                    Ok((c, _)) => break c,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            && start.elapsed() < Duration::from_secs(8) =>
                    {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(e) => return Err(e),
                }
            };
            client.set_nonblocking(false)?;
            client.set_read_timeout(Some(Duration::from_secs(5)))?;
            let mut input = BufReader::new(&client);
            let mut line = String::new();
            input.read_line(&mut line)?;
            assert_eq!(line.trim(), format!("GET /stock/v1/{path} HTTP/1.1"));
            let mut valid = false;
            for header in input.lines() {
                let header = header?;
                if header.is_empty() {
                    break;
                }
                if let Some((name, value)) = header.split_once(':')
                    && name.eq_ignore_ascii_case("Authorization")
                {
                    valid = value.trim() == format!("Token {TOKEN}");
                }
            }
            assert!(valid);
            write!(
                client,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )?;
        }
        Ok(())
    })
}

fn browse() -> Action {
    Action::Category {
        category: "Logic gates".into(),
    }
}

#[test]
fn http_library_loads_only_selected_parts_and_enforces_session_scope() -> Result<(), String> {
    for ttl in [0, 600] {
        let socket = TcpListener::bind("127.0.0.1:0").map_err(|why| why.to_string())?;
        let (mut db, library) = catalogue(&socket, ttl)?;
        assert!(library.run(Action::Status)?.0.is_none());
        assert!(library.run(browse()).is_err());
        let mut script = vec![
            ("", "200 OK", ROOT),
            ("categories.json", "200 OK", CATEGORIES),
        ];
        if ttl == 0 {
            script.push(("categories.json", "200 OK", CATEGORIES));
        }
        script.push(("parts/category/Logic%20gates.json", "200 OK", PARTS));
        if ttl == 0 {
            script.extend([
                ("categories.json", "200 OK", CATEGORIES),
                ("parts/category/Logic%20gates.json", "200 OK", PARTS),
            ]);
        }
        script.push(("parts/A1.json", "200 OK", DETAILS));
        let worker = server(socket, script);
        assert!(library.run(Action::Connect)?.0.is_some());
        assert!(
            library
                .run(Action::Category {
                    category: "other".into()
                })
                .is_err()
        );
        library.run(browse())?;
        library.run(browse())?;
        let import = |id: &str| Action::Import {
            category: "Logic gates".into(),
            part: id.into(),
        };
        assert!(library.run(import("unlisted")).is_err());
        let part = library
            .run(import("A1"))?
            .1
            .ok_or("missing selected part")?;
        worker
            .join()
            .map_err(|_| "server")?
            .map_err(|e| e.to_string())?;
        let id = db.add_parts("Stock", vec![part])?;
        assert_eq!(db.detail(id)?.footprint_id, Some(3));
        let entry = placement(db.item(id)?, 1, 1)?;
        assert_eq!(entry.name, "AND");
        assert_eq!(entry.category, "Stock");
        let Symbol::Library {
            fields,
            include_in_bom,
            exclude_from_sim,
            ..
        } = entry.symbol
        else {
            return Err("symbol".into());
        };
        assert!(!include_in_bom && !exclude_from_sim);
        assert!(fields.iter().any(|(k, v)| k == "MPN" && v == "LG42"));
        let Asset::Symbol(bound) = db.detail(id)?.asset else {
            return Err("not bound".into());
        };
        assert_eq!(
            bound.simulation.map(|s| s.model).as_deref(),
            Some("FastGate")
        );
        assert!(library.run(Action::Disconnect)?.0.is_none());
        assert!(library.run(import("A1")).is_err());
        assert_eq!(db.find("LG42", 0, false).total, 1);
    }
    Ok(())
}

#[test]
fn http_library_does_not_follow_redirects_or_echo_credentials() -> Result<(), String> {
    for (status, body, expected) in [
        ("302 Found\r\nLocation: /other", TOKEN, "302"),
        ("403 Forbidden", TOKEN, "403"),
        (
            "200 OK",
            r#"{"parts":"","categories":"synthetic-local-12\u0033"}"#,
            "credentials",
        ),
    ] {
        let socket = TcpListener::bind("127.0.0.1:0").map_err(|why| why.to_string())?;
        let (_, library) = catalogue(&socket, 10)?;
        let worker = server(socket, vec![("", status, body)]);
        let message = library
            .run(Action::Connect)
            .err()
            .ok_or("unexpected connection")?;
        assert!(!message.contains(TOKEN) && message.contains(expected));
        assert!(library.run(Action::Status)?.0.is_none());
        worker
            .join()
            .map_err(|_| "server")?
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
