fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = BufWriter::new(File::create("capture_dab.bin")?);  // For DAB
    // let mut out = BufWriter::new(File::create("capture_dab_scan.bin")?);  // For FM
    let api = HidApi::new()?;
    let device = api.open(VID, PID)?;

    let (cmd_tx, cmd_rx) = mpsc::channel::<Vec<u8>>();
    let (resp_tx, resp_rx) = mpsc::channel::<Vec<u8>>();

    thread::spawn(move || hid_worker(device, cmd_rx, resp_tx));

    // Gestion de Ctrl+C (ajoutez `ctrlc = "3"` dans Cargo.toml)
    let running = Arc::new(AtomicBool::new(true));
    {
        let running = running.clone();
        ctrlc::set_handler(move || running.store(false, Ordering::SeqCst))?;
    }

    // Commande de démarrage du flux pour le DAB
    let cmd_start = make_cmd(
        0x01,
        &[(2, 0x02), (5, 0x09), (6, 0xF2)],
    );
    cmd_tx.send(cmd_start)?;
    let tune_index: u32 = 23;
    let service_id: u32 = 0xF201;
    let component_id: u32 = 0x01FE0008;

    // Boucle de réception du flux continu
    let mut count: u64 = 0;
    while running.load(Ordering::SeqCst) {
        match resp_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(resp) => {
                count += 1;
                // Traitez ici vos 64 octets (affichage, fichier, décodage…)
                // dans la boucle de réception :
                out.write_all(&resp)?; // 64 octets par rapport, donc relecture par blocs de 64
                // println!("#{count} : {:02X?}", resp);
            }
            Err(RecvTimeoutError::Timeout) => {
                // Pas de données depuis 200 ms : on revérifie le drapeau d'arrêt
            }
            Err(RecvTimeoutError::Disconnected) => {
                eprintln!("Le thread HID s'est arrêté (périphérique débranché ?)");
                return Ok(());
            }
        }
    }

    // Arrêt : envoi de la commande d'arrêt
    println!("Arrêt demandé...");
    let cmd_stop = make_cmd(0x00, &[(4, 0x03), (5, 0xF0)]);

    cmd_tx.send(cmd_stop)?;

    // Vidage des rapports encore en transit jusqu'à 500 ms de silence
    let mut last = Instant::now();
    while last.elapsed() < Duration::from_millis(500) {
        if resp_rx.recv_timeout(Duration::from_millis(50)).is_ok() {
            last = Instant::now(); // le flux n'est pas encore tari
        }
    }

    println!("Flux terminé ({count} rapports reçus).");
    Ok(())
}