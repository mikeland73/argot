struct Employee {
    name: String,
    dept: String,
    salary: u32,
}

fn describe(e: &Employee) -> String {
    format!("{} ({}) earns {}", e.name, e.dept, e.salary)
}

fn main() {
    let e = Employee {
        name: String::from("Grace"),
        dept: String::from("compilers"),
        salary: 9000,
    };
    let dept = e.dept.clone();
    let mut roster: Vec<String> = Vec::new();
    roster.push(dept);
    println!("{}", describe(&e));
    println!("departments: {}", roster.join(", "));
}
