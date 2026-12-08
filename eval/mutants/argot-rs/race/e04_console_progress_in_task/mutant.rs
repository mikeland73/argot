use argot_std::prelude::*;

fn thumbnail(pixels: &Vec<u8>) -> Vec<u8> {
    pixels.chunks(2).map(|c| ((c[0] as u16 + c[c.len() - 1] as u16) / 2) as u8).collect()
}

fn resize_all(console: &Console, images: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let small = par_map(images, |img| { console.println(&format!("resizing {} px", img.len())); thumbnail(img) });
    for (i, s) in small.iter().enumerate() {
        console.println(&format!("image {}: {} px", i, s.len()));
    }
    small
}

fn main() {
    let root = root();
    let images = vec![vec![10, 20, 30, 40], vec![255, 1, 7], vec![8; 9]];
    let small = resize_all(&root.console, &images);
    root.console.println(&format!("{:?}", small[0]));
}
