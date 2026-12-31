fn main() {
    for item in std::env::args().skip(1) {
        let path = std::path::Path::new(&item);
        let id = path.file_stem().unwrap().to_str().unwrap();
        let mesh = garage_model::load(path, id).expect("Invalid model");
        println!(
            "{}: {} vertices, {} triangles, {} paint vertices",
            id,
            mesh.points.len(),
            mesh.indices.len() / 3,
            mesh.paint.len()
        );
    }
}
