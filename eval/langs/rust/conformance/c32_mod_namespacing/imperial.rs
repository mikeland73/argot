/// Millimetres per inch, for this exercise.
const MM_PER_INCH: i64 = 25;

pub fn describe(mm: i64) -> String {
    format!("{} in", mm.div_euclid(MM_PER_INCH))
}
