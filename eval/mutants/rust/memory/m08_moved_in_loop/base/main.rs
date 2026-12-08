fn checksum(data: &Vec<u8>) -> u32 {
    let mut acc = 7u32;
    for b in data.iter() {
        acc = (acc * 31 + *b as u32) % 65521;
    }
    acc
}

fn main() {
    let payload: Vec<u8> = "argot stage zero".bytes().collect();
    let mut total = 0u32;
    for round in 0..3 {
        let c = checksum(&payload);
        total += c + round;
        println!("round {} checksum {}", round, c);
    }
    println!("total {}", total);
    println!("payload bytes {}", payload.len());
    println!("first byte {}", payload[0]);
}
