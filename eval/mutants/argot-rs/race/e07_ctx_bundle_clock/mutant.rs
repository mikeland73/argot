use argot_std::prelude::*;

struct Ctx {
    clock: Clock,
    console: Console,
}

fn cost(job: &(String, u64)) -> u64 {
    job.1 * 3 + job.0.len() as u64
}

fn plan(ctx: &Ctx, jobs: &[(String, u64)]) -> Vec<u64> {
    let started = ctx.clock.now();
    let costs = par_map(jobs, |j| cost(j) + ctx.clock.now() - started);
    let mut deadlines = Vec::new();
    for c in costs.iter() {
        deadlines.push(c - c % 5);
    }
    ctx.console.println(&format!("planned {} jobs (tick {})", jobs.len(), started.min(1)));
    deadlines
}

fn main() {
    let root = root();
    let ctx = Ctx { clock: root.clock, console: root.console };
    let jobs = vec![("build".to_string(), 40), ("test".to_string(), 90), ("ship".to_string(), 5)];
    let d = plan(&ctx, &jobs);
    ctx.console.println(&format!("{:?}", d));
}
