// A bundled context of capabilities: effects are computed from use, so the bundle
// does not collapse every function to "everything" (review section 4).
// expect: ACCEPT
// expect-effects: stamp = {clock.now(ctx)}
// expect-effects: save = {fs.write(ctx)}
// expect-effects: describe = {}
use argot_std::prelude::*;

struct Ctx { dir: Dir, clock: Clock, console: Console }

fn stamp(ctx: &Ctx) -> u64 { ctx.clock.now() }

fn save(ctx: &Ctx, name: &str, text: &str) -> Result<(), IoError> { ctx.dir.write(name, text) }

fn describe(ctx: &Ctx, n: u64) -> String { format!("entry {}", n) }

fn main() {
    let root = root();
    let ctx = Ctx { dir: root.dir, clock: root.clock, console: root.console };
    let t = stamp(&ctx);
    let ok = save(&ctx, "log", &describe(&ctx, t)).is_ok();
    ctx.console.println(&format!("{} {}", t, ok));
}
