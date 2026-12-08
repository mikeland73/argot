pub fn describe(mm: i64) -> String {
    format!("{} cm {} mm", mm.div_euclid(10), mm.rem_euclid(10))
}
