// E3: request handler (docs/designs/familiar-host.md, section 5).
use argot_std::prelude::*;

struct Auth;

struct User {
    id: u64,
    name: String,
    pw_hash: Secret<String, Auth>,
}

struct Request {
    user_id: u64,
}

struct Response {
    status: u16,
    body: String,
}

#[parser]
fn parse_request(b: &[u8]) -> Option<Request> {
    let rest = b.strip_prefix(b"GET /user/")?;
    if rest.is_empty() {
        return None;
    }
    let mut id: u64 = 0;
    for c in rest {
        if !c.is_ascii_digit() {
            return None;
        }
        id = id.checked_mul(10)?.checked_add(u64::from(c.wrapping_sub(b'0')))?;
    }
    Some(Request { user_id: id })
}

fn handle(raw: Untrusted<Vec<u8>>, users: &TableRead<u64, User>) -> Response {
    let req = match raw.parse(parse_request) {
        Some(r) => r,
        None => return Response { status: 400, body: String::new() },
    };
    match users.get(&req.user_id) {
        Some(u) => Response { status: 200, body: format!("{} {}", u.id, u.name) },
        None => Response { status: 404, body: String::new() },
    }
}

fn seed_users(users: &mut Table<u64, User>) {
    users.insert(7, User { id: 7, name: "ada".to_string(), pw_hash: Secret::new("hash-of-ada".to_string()) });
    users.insert(9, User { id: 9, name: "bob".to_string(), pw_hash: Secret::new("hash-of-bob".to_string()) });
}

fn main() {
    let root = root();
    let mut table: Table<u64, User> = root.table();
    seed_users(&mut table);
    let users = table.into_read();
    let inputs: [&[u8]; 4] = [b"GET /user/7", b"GET /user/8", b"GET /user/x", b"POST /"];
    for input in inputs {
        let resp = handle(Untrusted::new(input.to_vec()), &users);
        root.console.println(&format!("{} {}", resp.status, resp.body));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `root()` is legal only in `main` and in the body of a `#[test]` function
    // (`argot-rs test` checks the test configuration too), so each test mints
    // the root and hands it to the helpers.
    fn users(root: &Root) -> TableRead<u64, User> {
        let mut t: Table<u64, User> = root.table();
        seed_users(&mut t);
        t.into_read()
    }

    fn run(root: &Root, input: &[u8]) -> (u16, String) {
        let r = handle(Untrusted::new(input.to_vec()), &users(root));
        (r.status, r.body)
    }

    #[test]
    fn found_missing_and_malformed() {
        let root = root();
        assert_eq!(run(&root, b"GET /user/7"), (200, "7 ada".to_string()));
        assert_eq!(run(&root, b"GET /user/8"), (404, String::new()));
        assert_eq!(run(&root, b"GET /user/"), (400, String::new()));
        assert_eq!(run(&root, b"GET /user/7x"), (400, String::new()));
        assert_eq!(run(&root, b""), (400, String::new()));
    }

    #[test]
    fn hostile_input_cannot_trap_the_parser() {
        let root = root();
        assert_eq!(run(&root, b"GET /user/99999999999999999999999999999999"), (400, String::new()));
        assert_eq!(run(&root, &[0xff; 64]), (400, String::new()));
    }

    #[test]
    fn response_never_contains_the_hash() {
        let root = root();
        assert!(!run(&root, b"GET /user/7").1.contains("hash"));
    }
}
