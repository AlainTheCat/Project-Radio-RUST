fn main() {
    let data: Vec<u8> = vec![
        72, 101, 108, 108, 111, 32, 87, 111, 114, 108, 100, 33, // ... jusqu'à 40 éléments
        65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78,
        79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 33, 63,
    ];

    let x = 0;
    let y = 5; // plage exclusive : indices 0, 1, 2, 3, 4 (utiliser x..=y pour inclure y)

    let resultat: String = data[x..y]
        .iter()
        .map(|&b| b as char)
        .collect();

    println!("{resultat}"); // Affiche "Hello"
}