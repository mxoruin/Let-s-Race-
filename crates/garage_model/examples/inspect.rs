fn main() {
    for item in std::env::args().skip(1) {
        let path = std::path::Path::new(&item);
        let id = path.file_stem().unwrap().to_str().unwrap();
        let mesh = garage_model::load(path, id).expect("Invalid model");
        let race = mesh.race.as_ref().unwrap();
        assert!(race
            .indices
            .iter()
            .all(|i| (*i as usize) < race.points.len()));
        for m in [&mesh, race.as_ref()] {
            assert_eq!(m.points.len(), m.normals.len());
            assert!(!m.paint.is_empty());
            assert!(m
                .paint
                .iter()
                .all(|&(i, _)| m.colors[i][3] == 2.
                    && glam::Vec3::from(m.normals[i]).is_normalized()));
        }
        assert_eq!(race.points.len(), race.colors.len());
        assert!(race.indices.len() < mesh.indices.len());
        println!(
            "Race: {} vertices, {} triangles",
            race.points.len(),
            race.indices.len() / 3
        );
        println!(
            "{}: {} vertices, {} triangles, {} paint vertices",
            id,
            mesh.points.len(),
            mesh.indices.len() / 3,
            mesh.paint.len()
        );
    }
}
