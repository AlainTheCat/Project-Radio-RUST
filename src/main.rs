// use eframe::{egui::{self, accesskit::AriaCurrent::False}, wgpu::wgc::instance::CreateSurfaceError::FailedToCreateSurfaceForAnyBackend};
use eframe::egui::{self, Color32, Options, RichText};
use egui_extras::{Column, TableBuilder};
use serde::{Serialize,Deserialize};
use std::error::Error;
use std::fs;
// use std::fs::File;
use std::io::{BufReader, Read};
use std::collections::BTreeMap;

use hidapi::{HidApi, HidDevice};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use std::fs::File;
use std::io::{BufWriter, Write};

const VID: u16 = 0x1234; 
const PID: u16 = 0x4684; 
const REPORT_SIZE: usize = 40; // Taille du rapport selon votre descripteur HID

const NB_ROW: usize = 40; // Taille du tableau dans la fenêtre Scan
const IMAGE_SIZE: usize = 23400; // Taille d'une image
const FIELD_MARGIN: f32 = 10.0;


const DLS_ASCII: [u8; 256] = [
            32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32,
            32, 32, 32, 32, 32, 32, 32, 32, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
            48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71,
            72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95,
            96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115,
            116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 32, 225, 224, 233, 232, 237, 236, 243,
            242, 250, 249, 209, 199, 32, 223, 161, 32, 226, 228, 234, 235, 238, 239, 244, 246, 251, 252, 241,
            231, 32, 32, 32, 32, 170, 32, 169, 137, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 32, 186, 185,
            178, 179, 177, 32, 32, 32, 181, 191, 247, 176, 188, 189, 190, 167, 193, 192, 201, 200, 205, 204,
            211, 210, 218, 217, 32, 32, 154, 142, 208, 32, 194, 196, 202, 203, 206, 207, 212, 214, 219, 220,
            32, 32, 32, 158, 32, 32, 32, 197, 198, 140, 32, 253, 213, 216, 254, 32, 32, 32, 32, 32, 32, 32,
            227, 229, 230, 156, 32, 253, 245, 248, 32, 32, 32, 32, 32, 32, 32, 32];

const PTY: [&str; 33] = [
    "00 No program type",
    "01 News()",
    "02 Current(affairs)",
    "03 Information()",
    "04 Sport()",
    "05 Education()",
    "06 Drama()",
    "07 Culture()",
    "08 Science()",
    "09 Varied()",
    "10 Pop(music)",
    "11 Rock(music)",
    "12 Easy(listening)",
    "13 Light(classical)",
    "14 Serious(classical)",
    "15 Other(music)",
    "16 Weather()",
    "17 Finance()",
    "18 Children()",
    "19 Social(affairs)",
    "20 Religion()",
    "21 Phone-in",
    "22 Travel()",
    "23 Leisure()",
    "24 Jazz(music)",
    "25 Country(music)",
    "26 National(music)",
    "27 Oldies(music)",
    "28 Folk(music)",
    "29 Documentary()",
    "30 Alarm(Test)",
    "31 Alarm()",
    "Error"
];

const DI: [&str; 8] = [
    "Mono",
    "Stereo",
    "Not Artificial Head",
    "Artificial Head",
    "Not Compressed",
    "Compressed",
    "Static PTY",
    "Dynamic PTY",
 ];


#[derive(PartialEq, Clone, Copy)]
enum Page {
    FmRadio,
    DabRadio,
}

struct HidLink {
    cmd_tx: Sender<Vec<u8>>,
    resp_rx: Receiver<Vec<u8>>,
}

#[derive(Debug, Deserialize)]
struct Station {
    id: u32,
    channel: f32,
    enable: bool,
    name: String,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
struct Service {
    #[serde(rename = "serviceName")]
    service_name: String,
    #[serde(rename = "serviceID")]
    service_id: String,
    #[serde(rename = "componentID")]
    component_id: String,
    #[serde(rename = "tuneIndex")]
    tune_index: String,
    #[serde(rename = "tuneFrequency")]
    tune_frequency: String,
    #[serde(rename = "EID")]
    eid: String,
    #[serde(rename = "componentLabel")]
    component_label: String,
    #[serde(rename = "")]
    preset: String,
}

#[derive(Debug, Deserialize)]
struct Scan {
    tune_index: u32,
    frequency: u32,
    rssi: u32,
    valid: u32,
    nb_services: u32,
}

fn hid_worker(
    device: hidapi::HidDevice,
    cmd_rx: Receiver<Vec<u8>>,
    resp_tx: Sender<Vec<u8>>,
    ctx: egui::Context,
) {
    // ... votre code existant ...

    let mut buf = [0u8; REPORT_SIZE];
    loop {
        // 1. Envoyer les commandes en attente
        loop {
            match cmd_rx.try_recv() {
                Ok(cmd) => {
                    if let Err(e) = device.write(&cmd) {
                        eprintln!("HID write error: {e}");
                    }
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }

        // 2. Lire un rapport (timeout court : réactif aux nouvelles commandes)
        match device.read_timeout(&mut buf, 5) {
            Ok(0) => {}
            Ok(n) => {
                if resp_tx.send(buf[..n].to_vec()).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            Err(e) => {
                eprintln!("HID read error: {e}");
                return;
            }
        }
    }
}

fn make_cmd(code: u8, data: &[(usize, u8)]) -> Vec<u8> {
    let mut cmd = vec![0u8; REPORT_SIZE + 1];
    cmd[0] = 0x00; // Report ID
    cmd[1] = code;
    for &(idx, val) in data {
        cmd[idx] = val;
    }
    cmd
}

fn load_stations(path: &str) -> Result<Vec<Station>, Box<dyn Error>> {
    let content = fs::read_to_string(path)?;
    let stations: BTreeMap<u32, Station> = serde_json::from_str(&content)?;
    // BTreeMap itère dans l'ordre croissant des clés : "1", "2", ..., "10", ...
    Ok(stations.into_values().collect())
}

fn load_services(path: &str) -> Result<Vec<Service>, Box<dyn Error>> {
    let content = fs::read_to_string(path)?;
    let services: BTreeMap<u32, Service> = serde_json::from_str(&content)?;
    // BTreeMap itère dans l'ordre croissant des clés : "1", "2", ..., "10", ...
    Ok(services.into_values().collect())
}

fn extract_text(buffer: &[u8], start: usize, end: usize) -> String {
        buffer[start..end]
            .iter()
            .map(|&b| DLS_ASCII[b as usize] as char)
            .collect()
    }

// #[derive(Default)]
struct MyApp {
    // HID interface
    hid: Option<HidLink>,      // None si le device n'est pas branché
    status: String,
    rx_count: u64,
    last_report: Vec<u8>,
    // Main page
    page: Page,
    // Bottom Panel
    device: String,
    status1: String,
    status2: String,
    status3: String,
    status4: String,
    // buffer_out: Vec<u8>,
    // Central Panel Page Fm Radio
    on_fm: bool,
    ps1: String,
    ps2: String,
    ps3: String,
    ps4: String,
    program_service: String,
    selected_station: Option<usize>,
    frequency: f32,
    rta: Vec<String>,
    rtb: Vec<String>,
    text_a: String,
    text_b: String,
    date: String,
    time: String,
    rssi: i32,
    snr: i32,
    multipath: u32,
    stereo_blend: i32,
    frequency_offset: i32,
    // soft_mute: i32,
    high_cut: f32,
    soft_mute_attenuation: i32,
    program_id: String,
    program_type: String,
    di: String,
    stereo: String,
    head: String,
    compressed: String,
    dynamic: String,
    ta: bool,
    tp: bool,
    ms: bool,
    threshold: u8,
    mono_fm: bool,
    mute_fm: bool,
    output: String,
    volume: u32,
    stations: Vec<Station>,
    // station_name: String,
    emphasis: String,
    message: String,

    // Central Panel Page DabRadio
    on_dab: bool,
    service_list_not_available: bool,
    services: Vec<Service>,
    selected_service: Option<usize>,
    new_services: Vec<Service>,
    service_name: String,
    service_id: String,
    component_id: String,
    eid: String,
    component_label: String,
    // service: String,
    tune_frequency: u32,
    tune_index: u32,
    current_service: String,
    date_time: String,
    title: String,
    artist: String,
    title_artist: bool,
    nb_service_dab: u32,
    valid_dab: u32,
    rssi_dab: u32,
    snr_dab: u32,
    cnr_dab: u32,
    fic_quality_dab: u32,
    jack_status: u32,
    mono_dab: bool,
    mute_dab: bool,
    output_dab: String,
    message_dab: String,
    scan_loading: bool,
    bit_rate: u32,
    sample_rate: f32,
    audio_info: String,
    image_start: bool,
    new_image_ready: bool,
    image_bytes: Vec<u8>,
    index_image: u32,
    picture_name: String,
    texture: Option<egui::TextureHandle>,
    path_image: String,
    dls_type: u32,
    dls_length: u32,
    dynamic_label: String,
    pad_data_type: u32,
    pay_load_length: u32,
    mot_sls_type:u32,
    sls_length: u32,
    packet_index: u32,

    // Left Panel
    // submitted: bool,
    show_settings: bool,
    dark_mode: bool,
    selected_page: String,
    
    // Scan Window
    rows_scan: Vec<Scan>,
    scan_command: bool,
    scanning: String,
    scan_progress: f32,
    total_services: u32,

    // Ensemble Window
    ensemble: bool,
    ensemble_progress: f32,

}

impl MyApp {
// COMMON FUNCTIONS
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::default();      // charge JSON, état de l'interface...

        match Self::connect(&cc.egui_ctx) {
            Ok(link) => {
                app.hid = Some(link);
                app.status = "Connected".into();
            }
            Err(e) => {
                app.status = format!("Device missing: {e}");
            }
        }
        app
    }

    fn connect(ctx: &egui::Context) -> Result<HidLink, Box<dyn std::error::Error>> {
        let api = HidApi::new()?;
        let device = api.open(VID, PID)?;
        let (cmd_tx, cmd_rx) = mpsc::channel::<Vec<u8>>();
        let (resp_tx, resp_rx) = mpsc::channel::<Vec<u8>>();
        let ctx = ctx.clone();
        thread::spawn(move || hid_worker(device, cmd_rx, resp_tx, ctx));
        Ok(HidLink { cmd_tx, resp_rx })
    }
    /// Envoie une commande si le device est connecté
    fn send(&self, cmd: Vec<u8>) {
        if let Some(h) = &self.hid {
            let _ = h.cmd_tx.send(cmd);
        }
    }

    fn show_text(&mut self, ui: &mut egui::Ui, text: String, condition: bool) {
        let (text_color, background_color) = if condition {
            (Color32::GREEN, Color32::from_rgb(222, 255, 200))
        } else {
            (Color32::RED, Color32::from_rgb(255, 200, 210))
        };
        let mut text_ref: &str = &text;
        ui.add(
                egui::TextEdit::singleline(&mut text_ref)
                .desired_width(200.0)
                .text_color(text_color)
                .background_color(background_color)
                );
    }

// *** PAGE 1 - FM RADIO ***
    fn page1_ui(&mut self, ui: &mut egui::Ui) {
// TITLE PAGE 1
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            ui.heading(if self.selected_page.trim().is_empty() {
                "FM Radio"
            } else {
                &self.selected_page
            });
        });
        ui.add_space(20.0);

// MESSAGE
        ui.add_space(FIELD_MARGIN);
        let mut message_ref: &str = &self.message;
        ui.horizontal(|ui|{
            ui.label("Current order: ");
            ui.add(
                egui::TextEdit::singleline(&mut message_ref)
                .desired_width(200.0),
                );
        });
// ON & OFF FM RADIO
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            if ui.button("On FM Radio").clicked() {
                println!("On FM Radio");
                if self.on_fm == false {
                    self.on_fm = true;
                    let cmd = make_cmd(0x01, &[(2, 0x01), (3, 0x00), (4, 0x23), (5, 0x01), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x63), (14, 0x11), (15, 0x00)]);
                    let _ = self.send(cmd);
                };
            }
            if ui.button("Off FM Radio").clicked() {
                println!("Off DAB+");
            if self.on_fm == true {
                    self.on_fm = false;
                    let cmd = make_cmd(0x00, &[(2, 0x00), (3, 23), (4, 0x00), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
                    let _ = self.send(cmd);
                };
            }
        });
// SLIDER FREQUENCY
        ui.add_space(FIELD_MARGIN);
        ui.scope(|ui| {
            // let mut freq: f32 = self.frequency;
            ui.spacing_mut().slider_width = (ui.available_width() - 150.0).max(100.0);
            let response = ui.add(egui::Slider::new(&mut self.frequency, 88.0..=108.0)
                .text("Frequency")
                .step_by(0.1)
                .fixed_decimals(1),
            );
            if response.drag_stopped() {
                let text = format!("Frequency: {}", self.frequency);
                println!("{text}");
                let freq = (self.frequency * 100.0) as u64;
                let freq1 = (freq & 0xFF) as u8;
                let freq2 = ((freq & 0xFF00) >> 8) as u8 ;
                println!("Frequency {:#x}", freq);
                println!("Freq: {:#x} {:#x}", freq1, freq2);
                let cmd = make_cmd(0x030, &[(2, 0x00), (3, freq1), (4, freq2), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            }
        });
// TUNE & SEEK
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            if ui.button("Seek Down").clicked() {
            let cmd = make_cmd(0x31, &[(2, 0x00), (3, 0x01), (4, 0x00), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
            let _ = self.send(cmd);
            
            // self.seek_down();
        }
        if ui.button("Tune Down").clicked() {
            self.frequency -= 0.10;
            if self.frequency < 87.5 {
                self.frequency = 108.0
            }
            let freq = (self.frequency * 100.0) as u64;
            let freq1 = (freq & 0xFF) as u8;
            let freq2 = ((freq & 0xFF00) >> 8) as u8 ;
            // println!("Frequency {:#x}", freq);
            // println!("Freq: {:#x} {:#x}", freq1, freq2);
            let cmd = make_cmd(0x030, &[(2, 0x00), (3, freq1), (4, freq2), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
            let _ = self.send(cmd);
        }
        if ui.button("Tune Up").clicked() {
            self.frequency += 0.10;
            if self.frequency > 108.1 {
                self.frequency = 87.5
            }
            let freq = (self.frequency * 100.0) as u64;
            let freq1 = (freq & 0xFF) as u8;
            let freq2 = ((freq & 0xFF00) >> 8) as u8 ;
            // println!("Frequency {:#x}", freq);
            // println!("Freq: {:#x} {:#x}", freq1, freq2);
            let cmd = make_cmd(0x030, &[(2, 0x00), (3, freq1), (4, freq2), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
            let _ = self.send(cmd);
            // self.tune_up();
        }
        if ui.button("Seek Up").clicked() {
            let cmd = make_cmd(0x31, &[(2, 0x00), (3, 0x03), (4, 0x00), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
            let _ = self.send(cmd);
            // self.seek_up();
        }
        });
// DATE & TIME
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui|{

                ui.label("Date and Time: ");
                let mut date_ref: &str =&self.date;
                let mut time_ref: &str =&self.time;
                ui.add(
                egui::TextEdit::singleline(&mut date_ref)
                .desired_width(200.0),
                );
                ui.add(
                egui::TextEdit::singleline(&mut time_ref)
                .desired_width(200.0),
                );
                ui.end_row();
        });
// PROGRAM ID & PROGRAM TYPE
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {

            ui.label("Program ID :");
            let mut program_id_ref: &str = &self.program_id;
            ui.add(
                egui::TextEdit::singleline(&mut program_id_ref)
                .desired_width(100.0),
            );
            ui.label("Program Type :");
            let mut program_type_ref: &str = &self.program_type;
            ui.add(
                egui::TextEdit::singleline(&mut program_type_ref)
                .desired_width(200.0),
            );
        });
// PROGRAM SERVICE & FREQUENCY
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            ui.label("Program Service: ");
            let mut program_service_ref: &str = &self.program_service;
            ui.add(
                egui::TextEdit::singleline(&mut program_service_ref)
                .desired_width(200.0),
            );
            ui.label("Frequency: ");
            let mut frequency_ref: &str = &(self.frequency.to_string() + " Mhz");
            ui.add(
                egui::TextEdit::singleline(&mut frequency_ref)
                .desired_width(200.0),
            );
        });
// TEXTS A & B
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            ui.label("Text: ");
            let mut text_a_ref: &str = &self.text_a;
            ui.add(
                egui::TextEdit::singleline(&mut text_a_ref)
                .desired_width(400.0),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Text: ");
            let mut text_b_ref: &str = &self.text_b;
            ui.add(
                egui::TextEdit::singleline(&mut text_b_ref)
                .desired_width(400.0),
            );
        });
// MONO STEREO
        ui.add_space(FIELD_MARGIN);
        let mono_changed= ui.checkbox(&mut self.mono_fm, "Mono / Stereo");
        if mono_changed.changed() {
            if self.mono_fm {
                let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x02), (4, 0x03), (5, 0x01), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            } else {
                let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x02), (4, 0x03), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            }
        }
// MUTE
        ui.add_space(FIELD_MARGIN);
        let mute_changed = ui.checkbox(&mut self.mute_fm, "Mute or not");
        if mute_changed.changed() {
            if self.mute_fm {
                let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x01), (4, 0x03), (5, 0x03), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            } else {
                let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x01), (4, 0x03), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            }
        }
// OUTPUT TYPE
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            ui.label("Output: ");
            let mut output_ref: &str = &self.output;
            ui.add(
                egui::TextEdit::singleline(&mut output_ref)
                .desired_width(100.0),
            );
        });
// VOLUME
        ui.add_space(FIELD_MARGIN);
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 150.0).max(100.0);
            let response = ui.add(egui::Slider::new(&mut self.volume, 0..=60)
                .text("Volume"),
            );
            if response.drag_stopped() {
                let volume: u8 = (self.volume as u8) * 2;
                let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x00), (4, 0x03), (5, volume), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            }
        });
// DE-EMPHASIS
        ui.add_space(FIELD_MARGIN);
        let options = [
            ("USA", "USA 75 µs", 0_u8),
            ("Europe", "Europe 50 µs", 1_u8),
            ("Disabled", "Disabled", 2_u8),
        ];

        let selected_text = if self.emphasis.is_empty() {
            "Select De-emphasis"
        } else {
            options
                .iter()
                .find(|(key, _, _)| *key == self.emphasis)
                .map(|(_, label, _)| *label)
                .unwrap_or(&self.emphasis)
        };

        egui::ComboBox::from_label("De-emphasis")
            .selected_text(selected_text)
            .show_ui(ui, |ui| {
                for (key, label, val) in options {
                    if ui
                        .selectable_value(&mut self.emphasis, key.to_string(), label)
                        .changed()
                    {
                        
                        println!("De-emphasis: {}", val);
                        let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x00), (4, 0x39), (5, val), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
                        let _ = self.send(cmd);
                    }
                }
            });
        // let mut emphasis_changed = false;
        // egui::ComboBox::from_label("De-emphasis")
        //     .selected_text(if self.emphasis.is_empty() {
        //         "Select De-emphasis"
        //     } else {
        //         &self.emphasis
        //     })
        //     .show_ui(ui, |ui| {
        //         ui.selectable_value(&mut self.emphasis, "USA".to_string(), "USA 75 µs");
        //         ui.selectable_value(&mut self.emphasis, "Europe".to_string(), "Europe 50 µs");
        //         ui.selectable_value(&mut self.emphasis, "Disabled".to_string(), "Disabled");
        //     });
        //     if emphasis_changed {

        //     }
// THRESHOLD
        ui.add_space(FIELD_MARGIN);
        let mut threshold_changed= false;
        egui::ComboBox::from_label("Seek Threshold")
            .selected_text(self.threshold.to_string())
            .show_ui(ui, |ui| {
                for n in 0u8..=127 {
                    if ui
                    .selectable_value(&mut self.threshold, n, n.to_string())
                    .changed() {
                        threshold_changed = true;
                    }
                }
            });
        if threshold_changed {
            let thres = self.threshold;
            println!("Treshold: {}", thres);
            let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x02), (4, 0x32), (5, thres), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
        }
// SELECT STATION
        ui.add_space(FIELD_MARGIN);
        let selected_text = match self.selected_station {
            Some(i) => self.stations[i].name.trim().to_string(),
            None => "Select Station".to_string(),
        };
        let previous_station = self.selected_station;
        egui::ComboBox::from_label("Station Name")
            .selected_text(selected_text)
            .show_ui(ui, |ui| {
                for (i, station) in self.stations.iter().enumerate() {
                    ui.selectable_value(
                        &mut self.selected_station,
                        Some(i),
                        station.name.trim(),
                    );
                }
            });
        if self.selected_station != previous_station {
            if let Some(i) = self.selected_station {
                let station = &self.stations[i];
                let freq = (station.channel * 100.0) as u64;
                let freq1 = (freq & 0xFF) as u8;
                let freq2 = ((freq & 0xFF00) >> 8) as u8 ;
                // println!("Frequency {:#x}", freq);
                // println!("Freq: {:#x} {:#x}", freq1, freq2);
                let cmd = make_cmd(0x030, &[(2, 0x00), (3, freq1), (4, freq2), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            }
        }
// DI CODES
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            ui.label("DI Codes: ");
            let mut di_ref: &str = &self.di.to_string();
            ui.add(
                egui::TextEdit::singleline(&mut di_ref)
                .desired_width(50.0),
            );
            let mut stereo_ref: &str = &self.stereo;
            ui.add(
                egui::TextEdit::singleline(&mut stereo_ref)
                .desired_width(50.0),
            );
            let mut head_ref: &str = &self.head;
            ui.add(
                egui::TextEdit::singleline(&mut head_ref)
                .desired_width(150.0),
            );
            let mut compressed_ref: &str = &self.compressed;
            ui.add(
                egui::TextEdit::singleline(&mut compressed_ref)
                .desired_width(150.0),
            );
            let mut dynamic_ref: &str = &self.dynamic;
            ui.add(
                egui::TextEdit::singleline(&mut dynamic_ref)
                .desired_width(100.0),
            );
        });
// FLAGS
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            ui.label("Flags: ");
            self.show_text(ui, String::from("TA"), self.ta);
            self.show_text(ui, String::from("TP"), self.tp);
            self.show_text(ui, String::from("MS"), self.ms);
        });
// STATUS PROGRESS BAR
        ui.add_space(FIELD_MARGIN);
        let rssi_str = self.rssi.to_string();
        let snr_str = self.snr.to_string();
        let multipath_str = self.multipath.to_string();
        let stereo_blend_str = (self.stereo_blend & 0x7F).to_string();
        let frequency_offset_str = self.frequency_offset.to_string();
        let soft_mute_str = (self.soft_mute_attenuation & 0x1F).to_string();
        let high_cut_str = (self.high_cut / 10.0).to_string();
        ui.add(egui::ProgressBar::new((self.rssi as f32) / 100.0).show_percentage().text(format!("RSSI: {rssi_str} dbµV")));
        ui.add(egui::ProgressBar::new((self.snr as f32) / 100.0).show_percentage().text(format!("SNR: {snr_str} db")));
        ui.add(egui::ProgressBar::new((self.multipath as f32) / 100.0).show_percentage().text(format!("Multipath: {multipath_str}")));
        if (self.stereo_blend & 0x80) == 0x80 {
            ui.add(egui::ProgressBar::new(((self.stereo_blend & 0x7F) as f32) / 100.0).show_percentage().text(format!("Stereo Blend: {stereo_blend_str} %")));
        } else {
            ui.add(egui::ProgressBar::new(0.0).show_percentage().text(format!("Mono")));
        }
        ui.add(egui::ProgressBar::new((self.frequency_offset as f32).abs() / 100.0).show_percentage().text(format!("Frequency Offset: {frequency_offset_str} BPPM")));
        ui.add(egui::ProgressBar::new((self.soft_mute_attenuation & 0x1F) as f32  / 100.0).show_percentage().text(format!("Soft Mute: {soft_mute_str} db")));
        ui.add(egui::ProgressBar::new(self.high_cut / 1000.0).show_percentage().text(format!("High Cut: {high_cut_str} kHz")));
// TEST FUNCTION
        // ui.horizontal(|ui| {
        //     if ui.button("Test FM Radio").clicked() {
        //          if let Err(e) = self.test("capture_fm.bin") {
        //             eprintln!("Erreur de lecture de capture_fm.bin : {e}");
        //         }
        //     }
        // });
    }

// *** PAGE 2 DAB+ RADIO ***
    fn page2_ui(&mut self, ui: &mut egui::Ui) {
// TITLE PAGE 
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            ui.heading(if self.selected_page.trim().is_empty() {
                "DAB+ Radio"
            } else {
                &self.selected_page
            });
             ui.label("Work in progress");
        });
// MESSAGE
        ui.add_space(FIELD_MARGIN);
        let mut message_dab_ref: &str = &self.message_dab;
        ui.horizontal(|ui|{
            ui.label("Current order: ");
            ui.add(
                egui::TextEdit::singleline(&mut message_dab_ref)
                .desired_width(200.0),
                );
        });
// DATE & TIME
        ui.label("Date and Time: ");
        ui.horizontal(|ui| {
            let mut date_time_ref:&str = &self.date_time;
            ui.add(
                egui::TextEdit::singleline(&mut date_time_ref)
                .desired_width(600.0),
            )
        });
// SCAN & ON/ OFF BUTTONS FOR DAB+ RADIO
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            if ui.button("Scan").clicked() {
                self.scan_command = true;
                self.scan_loading = true;
                let cmd = make_cmd(0x40, &[(2, 0x01), (3, 0x00), (4, 0x00), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            }
            if ui.button("On DAB+").clicked() {
                println!("On DAB+");
                if self.on_dab == false {
                    self.on_dab = true;
                    let cmd = make_cmd(0x01, &[(2, 0x02), (5, 0x09), (6, 0xF2)]);
                    let _ = self.send(cmd);
                    // France Inter
                    let cmd = make_cmd(0x081, &[(2, 0x00), (3, 23), (4, 0x00), (5, 0x01), (6, 0xF2), (7, 0x00), (8, 0x00), (9, 0x08), (10, 0x00), (11, 0xFE), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
                    let _ = self.send(cmd);
                };
            }
            if ui.button("Off DAB+").clicked() {
                println!("Off DAB+");
            if self.on_dab == true {
                    self.on_dab = false;
                    let cmd = make_cmd(0x00, &[(2, 0x00), (3, 23), (4, 0x00), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x00), (13, 0x00), (14, 0x00), (15, 0x00)]);
                    let _ = self.send(cmd);
                };
            }
        });
// IMAGE DAB+ , INDEX & NAME
        ui.add_space(FIELD_MARGIN);
        if self.new_image_ready {
                let ctx = ui.ctx().clone();
                self.load_image(&ctx);
                self.new_image_ready = false;
            }
            if let Some(tex) = &self.texture {
                ui.image(tex); // ou ui.add(egui::Image::new(tex).max_width(400.0))
            } else {
                // self.path_image = String::from("C:/Users/alain/Documents/Rust/radio3/src/assets/dab_default.jpg");
                let uri = format!("file:///{}", self.path_image);
                ui.add(
                egui::Image::new(uri)
                    .fit_to_exact_size(egui::vec2(320.0, 240.0)),
                );
            }
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            let mut index_image_ref: &str = &self.index_image.to_string();
            ui.add(
                egui::TextEdit::singleline(&mut index_image_ref)
                .desired_width(100.0),
            );
            let mut picture_name_ref: &str = &self.picture_name;
            ui.add(
                egui::TextEdit::singleline(&mut picture_name_ref)
                .desired_width(500.0),
            );
        });
// SELECT SERVICE
        ui.add_space(FIELD_MARGIN);
        let selected_text = match self.selected_service {
            Some(i) => self.services[i].service_name.trim().to_string(),
            None => "Select Service".to_string(),
        };
        let previous = self.selected_service;
        egui::ComboBox::from_label("Service Name")
            .selected_text(selected_text)
            .show_ui(ui, |ui| {
                for (i, service) in self.services.iter().enumerate() {
                    ui.selectable_value(
                        &mut self.selected_service,
                        Some(i),
                        service.service_name.trim(),
                    );
                }
            });
        if self.selected_service != previous {
            if let Some(i) = self.selected_service {
                let service = &self.services[i];
                let tune_index: u8 = service.tune_index.trim().parse::<u8>().unwrap_or(0);
                let service_id: u64 = u64::from_str_radix(service.service_id.trim_start_matches("0x"), 16)
                    .expect("HID read error:");
                let sid5 = (service_id & 0xFF) as u8; 
                let sid6 = ((service_id & 0xFF00) >> 8) as u8;
                let sid7 = ((service_id & 0xFF0000) >> 16) as u8;
                let sid8 = ((service_id & 0xFF000000)  >> 32) as u8;
                let component_id: u64 = u64::from_str_radix(service.component_id.trim_start_matches("0x"), 16)
                    .expect("HID read error:");
                let cid9 = (component_id & 0xFF) as u8; 
                let cid10 = ((component_id & 0xFF00) >> 8) as u8;
                let cid11 = ((component_id & 0xFF0000) >> 16) as u8;
                let cid12 = ((component_id & 0xFF000000) >> 32) as u8;
                // println!("Tune Index {}", tune_index);
                // println!("Service Id: {:#x} {:#x} {:#x} {:#x}", sid5, sid6, sid7, sid8);
                // println!("Component Id Id: {:#x} {:#x} {:#x} {:#x}", cid9, cid10, cid11, cid12);
                let cmd = make_cmd(0x081, &[(2, 0x00), (3, tune_index), (4, 0x00), (5, sid5), (6, sid6), (7, sid7), (8, sid8), (9, cid9), (10, cid10), (11, cid11), (12, cid12), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            }
        }
// CURRENT SERVICE
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            ui.label("Current Service: ");
            let mut current_service_ref: &str = &self.current_service;
            ui.add(
                egui::TextEdit::singleline(&mut current_service_ref)
                .desired_width(400.0),
            );
        });
// TITLE & ARTIST
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            ui.label("Title: ");
            let mut title_ref: &str = &self.title;
            ui.add(
                egui::TextEdit::singleline(&mut title_ref)
                .desired_width(800.0),
            );
        });
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            ui.label("Artist: ");
            let mut artist_ref: &str = &self.artist;
            ui.add(
                egui::TextEdit::singleline(&mut artist_ref)
                .desired_width(800.0),
            );
        });
        let title_artist_changed= ui.checkbox(&mut self.title_artist, "Artist / Title");
        if title_artist_changed.changed() {
            self.on_title_artist_changed();
        // ui.add_space(FIELD_MARGIN);
        // ui.horizontal(|ui| {
        //     ui.label("Dynamic Label: ");
        //     let mut dynamic_label_ref: &str = &self.dynamic_label;
        //     ui.add(
        //         egui::TextEdit::singleline(&mut dynamic_label_ref)
        //         .desired_width(800.0),
        //     );
        // });
        }
// MONO/STEREO
        ui.add_space(FIELD_MARGIN);
        let mono_dab_changed= ui.checkbox(&mut self.mono_dab, "Mono / Stereo");
        if mono_dab_changed.changed() {
            if self.mono_dab {
                let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x02), (4, 0x03), (5, 0x01), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            } else {
                let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x02), (4, 0x03), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            }
        }
// MUTE
        ui.add_space(FIELD_MARGIN);
        let mute_dab_changed = ui.checkbox(&mut self.mute_dab, "Mute or not");
        if mute_dab_changed.changed() {
            if self.mute_dab {
                let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x01), (4, 0x03), (5, 0x03), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            } else {
                let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x01), (4, 0x03), (5, 0x00), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
                let _ = self.send(cmd);
            }
        }
// OUTPUT TYPE
        ui.add_space(FIELD_MARGIN);
        ui.horizontal(|ui| {
            ui.label("Output: ");
            let mut output_dab_ref: &str = &self.output_dab;
            ui.add(
                egui::TextEdit::singleline(&mut output_dab_ref)
                .desired_width(200.0),
            );
        });
// VOLUME DAB+
        ui.add_space(FIELD_MARGIN);
        let volume_changed = ui.add(egui::Slider::new(&mut self.volume, 1..=60).text("Volume"));
        if volume_changed.changed() {
            let volume: u8 = (self.volume as u8) * 2;
            let cmd = make_cmd(0x013, &[(2, 0x00), (3, 0x00), (4, 0x03), (5, volume), (6, 0x00), (7, 0x00), (8, 0x00), (9, 0x00), (10, 0x00), (11, 0x00), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
            let _ = self.send(cmd);
        }
// AUDIO INFO
        ui.add_space(FIELD_MARGIN);
        ui.label("Audio Info:: ");
        ui.horizontal(|ui| {
            let mut audio_info_ref:&str = &self.audio_info;
            ui.add(
                egui::TextEdit::singleline(&mut audio_info_ref)
                .desired_width(600.0),
            )
        });
// PROGRESS BAR STATUS
        ui.add_space(FIELD_MARGIN);
        let rssi_dab_str = self.rssi_dab.to_string();
        let snr_dab_str = self.snr_dab.to_string();
        let cnr_dab_str = self.cnr_dab.to_string();
        let fic_quality_dab_str = self.fic_quality_dab.to_string();
        ui.add(egui::ProgressBar::new(self.rssi_dab as f32 / 100.0).show_percentage().text(format!("RSSI: {rssi_dab_str} dbµV")));
        ui.add(egui::ProgressBar::new(self.snr_dab as f32 / 100.0).show_percentage().text(format!("SNR: {snr_dab_str} db")));
        ui.add(egui::ProgressBar::new(self.cnr_dab as f32 / 100.0).show_percentage().text(format!("Multipath: {cnr_dab_str} db")));
        ui.add(egui::ProgressBar::new(self.fic_quality_dab as f32 / 100.0).show_percentage().text(format!("Stereo Blend: {fic_quality_dab_str} %")));
        ui.add_space(FIELD_MARGIN);
// TEST DAB+ FUNCTIONS
        // ui.horizontal(|ui| {
        //     // if ui.button("Test Scan").clicked() {
        //     //     self.scan();
        //     // }
        //     if ui.button("Test List not available").clicked() {
        //         let buffer_in: Vec<u8> = vec! [0xFF, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x54, 0x53,
        //                  0x46, 0x20, 0x4A, 0x41, 0x5A, 0x5A, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20,
        //                  0x00, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //     }
        //     if ui.button("Test Service Info").clicked() {
        //         let buffer_in: Vec<u8> = vec! [0xC0, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x54, 0x53,
        //             0x46, 0x20, 0x4A, 0x41, 0x5A, 0x5A, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20,
        //             0x00, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.dab_get_service_info(&buffer_in);
        //     }
        //     if ui.button("Test Date/Time").clicked() {
        //         let buffer_in: Vec<u8> = vec! [0xBC, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0xE7, 0x07, 0x05, 0x0E, 0x0A, 0x04, 0x25,
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.dab_get_time(&buffer_in);
        //     }
        //     if ui.button("Test Audio Info").clicked() {
        //         let buffer_in: Vec<u8> = vec![0xBD, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x58, 0x00, 0x80, 0xBB, 0x26, 0x00,
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //     }
        // });
        // ui.horizontal(|ui| {
        //     if ui.button("Test Get Digital Service").clicked() {
        //         let buffer_in: Vec<u8> = vec! [0x84, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x20, 0x01, 0x00, 0x03, 0x80, 0x23, 0xF2,
        //                      0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x2F, 0x00, 0x00, 0x00, 0x00, 0x00,
        //                      0x00, 0x00, 0x4C, 0x45, 0x41, 0x4E, 0x20, 0x4F, 0x4E, 0x20, 0x4D, 0x45];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec! [0x84, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x01, 0x20, 0x20, 0x2D, 0x20, 0x54, 0x48, 0x4F,
        //                      0x4D, 0x41, 0x53, 0x20, 0x45, 0x4E, 0x48, 0x43, 0x4F, 0x20, 0x2F, 0x20, 0x53, 0x54,
        //                      0x45, 0x50, 0x48, 0x41, 0x4E, 0x45, 0x20, 0x4B, 0x45, 0x52, 0x45, 0x43];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec! [0x84, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x02, 0x03, 0x4B, 0x49, 0x00, 0x54, 0x48, 0x4F,
        //                      0x4D, 0x41, 0x53, 0x20, 0x45, 0x4E, 0x48, 0x43, 0x4F, 0x20, 0x2F, 0x20, 0x53, 0x54,
        //                      0x45, 0x50, 0x48, 0x41, 0x4E, 0x45, 0x20, 0x4B, 0x45, 0x52, 0x45, 0x43];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec! [0x84, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x1E, 0x01, 0x00, 0x03, 0x80, 0x23, 0xF2,
        //                      0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x00,
        //                      0x12, 0x00, 0x05, 0x01, 0x00, 0x09, 0x04, 0x0D, 0x1E, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);

        //     }

        //     if ui.button("Ensemble Show").clicked() {
        //         self.tuning_for_new_ensemble();
        //     }

        //     if ui.button("Part Info").clicked() {
        //         let buffer_in: Vec<u8> = vec![
        //             0x08, 0x80, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x4C, 0x12, 0x00, 0x00, 0x00, 0x00, 0x4C, 0x12, 
        //             0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x50, 0x49, 0x43, 
        //             0x31, 0x38, 0x4C, 0x46, 0x32, 0x35, 0x4B, 0x35, 0x30, 0x00];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0x09, 0x80, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x02, 0xFF, 
        //             0x44, 0x41, 0x42, 0x20, 0x53, 0x48, 0x49, 0x45, 0x4C, 0x44, 
        //             0x20, 0x4F, 0x6C, 0x65, 0x64, 0x20, 0x53, 0x48, 0x31, 0x31, 
        //             0x30, 0x36, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0x12, 0x80, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x06, 0x00, 
        //             0x0A, 0x00, 0x85, 0x3D, 0x00, 0x00, 0x01, 0x01, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0xB2, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x04, 0x05, 
        //             0x3C, 0x09, 0x64, 0x13, 0x00, 0x00, 0x70, 0x41, 0x03, 0x00, 
        //             0x17, 0xFF, 0x1F, 0x00, 0x42, 0x00, 0x0A, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0xBC, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0xEA, 0x07, 
        //             0x0C, 0x06, 0x14, 0x2F, 0x14, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0xBD, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x58, 0x00, 
        //             0x80, 0xBB, 0x26, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0xC0, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x01, 
        //             0x00, 0x00, 0x46, 0x52, 0x41, 0x4E, 0x43, 0x45, 0x20, 0x49, 
        //             0x4E, 0x54, 0x45, 0x52, 0x20, 0x20, 0x20, 0x20, 0xF0, 0x01, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0xB2, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x04, 0x05, 
        //             0x3C, 0x0A, 0x64, 0x13, 0x00, 0x00, 0x70, 0x41, 0x03, 0x00, 
        //             0x17, 0x00, 0x1F, 0x00, 0x42, 0x00, 0x0A, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0xBC, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0xEA, 0x07, 
        //             0x0C, 0x06, 0x14, 0x2F, 0x16, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //         let buffer_in: Vec<u8> = vec![
        //             0xBD, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x58, 0x00, 
        //             0x80, 0xBB, 0x26, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 
        //             0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        //         self.on_read(&buffer_in);
        //     }
        //     if ui.button("Test").clicked() {
        //         // self.test();
        //         if let Err(e) = self.test("capture_dab.bin") {
        //             eprintln!("Erreur de lecture de capture.bin : {e}");
        //         }
        //     }
        //     if ui.button("Test Open DAB").clicked() {
        //         // self.open_dab();
        //         println!("On DAB+");
        //         // if let Err(e) = self.test("capture_dab_scan.bin") {
        //         //     eprintln!("Erreur de lecture de capture.bin : {e}");
        //         // }
        //         let cmd = make_cmd(0x01, &[(2, 0x02), (5, 0x09), (6, 0xF2)]);
        //         let _ = self.send(cmd);

        //         let cmd = make_cmd(0x081, &[(2, 0x00), (3, 23), (4, 0x00), (5, 0x01), (6, 0xF2), (7, 0x00), (8, 0x00), (9, 0x08), (10, 0x00), (11, 0xFE), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
        //         let _ = self.send(cmd);


        //     }
        // });
    }
// *** COMMON FUNCTIONS ***
    fn setup_theme(&self, ctx: &egui::Context) {
        // Dark / Light Mode
        if self.dark_mode {
            ctx.set_visuals(egui::Visuals::dark());
        } else {
            ctx.set_visuals(egui::Visuals::light());
        }
    }
// READING TEST FILES
    // fn test(&mut self, my_file: &str) -> std::io::Result<()> {

    //     let file = File::open(my_file)?;
    //     let mut reader = BufReader::new(file);

    //     let mut buf = [0u8; REPORT_SIZE];
    //     let mut count: u64 = 0;

    //     loop {
    //         match reader.read_exact(&mut buf) {
    //             Ok(()) => {
    //                 count += 1;
    //                 // Traitement d'un rapport : ici, simple affichage des 16 premiers octets
    //                 // if count <= 16 {
    //                 //     println!("#{count} : {:02X?}", &buf[..40]);
    //                 // }
    //                 if count <= 1000 {
    //                 // let hex_bytes: Vec<String> = buf[..40]
    //                 //     .iter()
    //                 //     .map(|b| format!("0x{:02X}", b))
    //                 //     .collect();
    //                 // println!("#{count} : [{}]", hex_bytes.join(", "));
    //                 self.on_read(&buf);
    // }
    //             }
    //             // Fin de fichier : soit propre, soit dernier bloc incomplet
    //             Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
    //             Err(e) => return Err(e),
    //         }
    //     }

    //     println!("{count} rapports lus");
    //     Ok(())
    // }

// *** FM RADIO FUNCTIONS ***
    fn save_services(& self, services: &[Service]) -> Result<(), Box<dyn std::error::Error>> {
    // Numérotation à partir de 1, dans l'ordre du vecteur
    let map: BTreeMap<u32, &Service> = services
        .iter()
        .enumerate()
        .map(|(i, s)| (i as u32 + 1, s))
        .collect();

    // Indentation de 4 espaces comme dans ton modèle
    let mut buf = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    map.serialize(&mut ser)?;

    std::fs::write("services_new.json", buf)?;
    Ok(())
}

    fn fm_rsq_status(&mut self, buffer: &[u8]) {
        let channel = (f32::from(buffer[11]) * 256.0 + f32::from(buffer[10])) / 100.0;
        self.frequency = channel;

        let offset = i32:: from(buffer[12]);
        if offset < 128 {
            self.frequency_offset = offset;
        } else {
            self.frequency_offset =  offset - 256;
            // println!("Offset: {}", offset);
        }

        let rssi_b = i32::from(buffer[13]);
        if  rssi_b < 128 {
            self.rssi = rssi_b;
        } else {
            self.rssi = rssi_b - 256;
        }

        let snr_b = i32::from(buffer[14]);
        if  snr_b < 128 {
            self.snr = snr_b;
        } else {
            self.snr = snr_b - 256;
        }

        self.multipath = u32::from(buffer[15]);


    }

    fn fm_acf_status(&mut self, buffer: &[u8]) {
        self.soft_mute_attenuation = i32::from(buffer[10]);
        self.high_cut =  f32::from(buffer[11]);
        // println!("High Cut: {}", self.high_cut);
        self.stereo_blend = i32::from(buffer[12]);
        // println!("Stereo blend: {}", self.stereo_blend);

    }

    fn fm_rds_status(&mut self, buffer: &[u8]) {
        let rdsa_l = u8::from(buffer[16]);
        let rdsa_h = u8::from(buffer[17]);
        let rdsb_l = u8::from(buffer[18]);
        let rdsb_h = u8::from(buffer[19]);
        let rdsc_l = u8::from(buffer[20]);
        let rdsc_h = u8::from(buffer[21]);
        let mut rdsd_l = u8::from(buffer[22]);
        let mut rdsd_h = u8::from(buffer[23]);

        self.program_id = format!("{:02X}{:02X}", rdsa_h, rdsa_l);
        let mut pty = ((u64::from(rdsb_h) & 0x03)  << 8) + (u64::from((rdsb_l) & 0xE0) >> 32);
        if pty > 32 {
            pty = 32;
        }
        self.program_type = String::from(PTY[pty as usize]);
        let group_type = rdsb_h & 0xF0;

        if group_type == 0x00 {
            let di_segment = rdsb_l & 0x03;
            let di = rdsb_l & 0x07;
            let ta = rdsb_l & 0x10;
            let tp = rdsb_h & 0x04;
            let ms = rdsb_l & 0x08;
            self.di = format!("{:02X}", di);
            if ta == 0x10 {
                self.ta = true;
            } else {
                self.ta = false;
            }
            if tp == 0x04 {
                self.tp = true;
            } else {
                self.tp = false;
            }
            if ms == 0x08 {
                self.ms = true;
            } else {
                self.ms = false;
            }

            match di {
                0x00 => {self.stereo = String::from(DI[0]);},
                0x01 => {self.head = String::from(DI[2]);},
                0x02 => {self.compressed = String::from(DI[4]);},
                0x03 => {self.dynamic = String::from(DI[6]);},
                0x04 => {self.stereo = String::from(DI[1]);},
                0x05 => {self.head = String::from(DI[3]);},
                0x06 => {self.compressed = String::from(DI[5]);},
                0x07 => {self.dynamic = String::from(DI[7]);},
                _ => (),
            }

            if (rdsd_h < 0x20) | (rdsd_h > 0x7E) {
                rdsd_h = 0x20;
            }
            if (rdsd_l < 0x20) | (rdsd_l > 0x7E) {
                rdsd_l = 0x20;
            }

            match di_segment {
                0x00 => {
                    self.ps1 = String::from("");
                    self.ps1.push(char::from(rdsd_h));
                    self.ps1.push(char::from(rdsd_l));
                },
                0x01 => {
                    self.ps2 = String::from("");
                    self.ps2.push(char::from(rdsd_h));
                    self.ps2.push(char::from(rdsd_l));
                },
                0x02 => {
                    self.ps3 = String::from("");
                    self.ps3.push(char::from(rdsd_h));
                    self.ps3.push(char::from(rdsd_l));
                },
                0x03 => {
                    self.ps4 = String::from("");
                    self.ps4.push(char::from(rdsd_h));
                    self.ps4.push(char::from(rdsd_l));
                },
                _ => ()
            }
            self.program_service = format!("{}{}{}{}", self.ps1, self.ps2, self.ps3, self.ps4);
            // println!("Program service: {}", self.program_service)

        }
        if group_type == 0x20 {
            let text_segment = rdsb_l & 0x0F;
            let text_ab_flag = rdsb_l & 0x10;
            let mut rtxx = String::from("");
            if rdsc_h.is_ascii() && rdsc_l.is_ascii() && rdsd_h.is_ascii() && rdsd_l.is_ascii() {
                rtxx.push(char::from(rdsc_h));
                rtxx.push(char::from(rdsc_l));
                rtxx.push(char::from(rdsd_h));
                rtxx.push(char::from(rdsd_l));
            }
            match text_ab_flag {
                0x00 => {
                    match text_segment {
                        0 => {self.rta[0] = rtxx;},
                        1 => {self.rta[1] = rtxx;},
                        2 => {self.rta[2] = rtxx;}
                        3 => {self.rta[3] = rtxx;},
                        4 => {self.rta[4] = rtxx;},
                        5 => {self.rta[5] = rtxx;},
                        6 => {self.rta[6] = rtxx;},
                        7 => {self.rta[7] = rtxx;},
                        8 => {self.rta[8] = rtxx;},
                        9 => {self.rta[9] = rtxx;},
                        10 => {self.rta[10] = rtxx;},
                        11 => {self.rta[11] = rtxx;},
                        12 => {self.rta[12] = rtxx;},
                        13 => {self.rta[13] = rtxx;},
                        14 => {self.rta[14] = rtxx;},
                        15 => {self.rta[15] = rtxx;},
                        _ => (),
                    }
                    self.text_a = format![
                        "{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}", 
                        self.rta[0], 
                        self.rta[1], 
                        self.rta[2], 
                        self.rta[3], 
                        self.rta[4] , 
                        self.rta[5], 
                        self.rta[6], 
                        self.rta[7], 
                        self.rta[8], 
                        self.rta[9], 
                        self.rta[10], 
                        self.rta[11], 
                        self.rta[12], 
                        self.rta[13], 
                        self.rta[14], 
                        self.rta[15]
                    ]
                },
                0x10 => {
                    match text_segment {
                        0 => {self.rtb[0] = rtxx;},
                        1 => {self.rtb[1] = rtxx;},
                        2 => {self.rtb[2] = rtxx;}
                        3 => {self.rtb[3] = rtxx;},
                        4 => {self.rtb[4] = rtxx;},
                        5 => {self.rtb[5] = rtxx;},
                        6 => {self.rtb[6] = rtxx;},
                        7 => {self.rtb[7] = rtxx;},
                        8 => {self.rtb[8] = rtxx;},
                        9 => {self.rtb[9] = rtxx;},
                        10 => {self.rtb[10] = rtxx;},
                        11 => {self.rtb[11] = rtxx;},
                        12 => {self.rtb[12] = rtxx;},
                        13 => {self.rtb[13] = rtxx;},
                        14 => {self.rtb[14] = rtxx;},
                        15 => {self.rtb[15] = rtxx;},
                        _ => (),
                    }
                    self.text_b = format![
                        "{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}{}", 
                        self.rtb[0], 
                        self.rtb[1], 
                        self.rtb[2], 
                        self.rtb[3], 
                        self.rtb[4] , 
                        self.rtb[5], 
                        self.rtb[6], 
                        self.rtb[7], 
                        self.rtb[8], 
                        self.rtb[9], 
                        self.rtb[10], 
                        self.rtb[11], 
                        self.rtb[12], 
                        self.rtb[13], 
                        self.rtb[14], 
                        self.rtb[15]
                    ]
                }
                _ => (),

            }
            
        }

        if group_type == 0x40 {
            let mut hour  = f32::from(rdsd_h & 0xF0) / 16.0 + f32::from(rdsc_l & 0x01) * 16.0;
            // println!("hour: {}", hour);
            let mut minute  = f32::from(rdsd_l & 0xC0) / 64.0 + f32::from(rdsd_h & 0x0F) * 4.0;
            // println!("minute f32: {}", minute);
            let local_time = f32::from(rdsd_l & 0x20);
            // println!("local time: {}", local_time);
            let local_time_offset = f32::from(rdsd_l & 0x1F) * 30.0;
            // println!("local time offset: {}", local_time_offset);
            let minute_temp = (hour * 60.0) + minute;
            // println!("minute temp: {}", minute_temp);

            if local_time == 0.0 {
                hour = ((minute_temp + local_time_offset) / 60.0).trunc();
                minute = (minute_temp + local_time_offset) - (hour * 60.0);
                if hour >= 24.0 {
                    hour -= 24.0;
                }
                // println!("minute 0.0: {}", minute);
            } else {
                hour = ((minute_temp - local_time_offset) / 60.0).trunc();
                minute = (minute_temp - local_time_offset) - (hour * 60.0);
                if hour < 0.0 {
                    hour += 24.0;
                }
                // println!("minute !0.0: {}", minute);
            }

            self.time = format!("{:02}:{:02}:00 ", hour as u32, minute as u32);
            // println!("Minute: {}", minute);
            println!("Time: {}", self.time);

            // let mjd: i32 = ((((i32::from)rdsd_h * 256) + (i32::from(rdsd_l & 0xFE)) / 2) + (i32::from(rdsd_l & 0x03) * 32768);
            let mjd = (i32::from(rdsc_h) * 256 + i32::from(rdsc_l & 0xFE)) / 2  + i32::from(rdsb_l & 0x03) * 32768;
            self.date = self.date_fn(mjd);

        }

    }

    // fn seek_down(&mut self) {
    //     self.message = "Seek Down clicked".to_owned();
    // }
    // fn seek_up(&mut self) {
    //     self.message = "Seek Up clicked".to_owned();
    // }
    // fn tune_down(&mut self) {
    //     self.message = "Tune Down clicked".to_owned();
    // }
    // fn tune_up(&mut self) {
    //     self.message = "Tune Up clicked".to_owned();
    // }
    // fn on_mono_changed(&mut self) {
    //     self.message = if self.mono {
    //         "Stereo".to_owned()
    //     } else {
    //         "Mono".to_owned()
    //     };
    // }
    // fn on_mute_changed(&mut self) {
    //     self.message = if self.mute {
    //         "Mute".to_owned()
    //     } else {
    //         "Sound".to_owned()
    //     };
    // }
    fn date_fn(&self, mjd: i32) -> String {
        let week = vec!["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
            let k: i32;
            let y_prime = ((mjd as f32 - 15078.2) / 365.25) as i32;
            let val1 = (y_prime as f32 * 365.25) as i32;
            let m_prime  = ((mjd as f32 - 14956.1 - val1 as f32) / 30.6001) as i32;
            let val2 = (y_prime as f32 * 365.25) as i32;
            let val3 = (m_prime as f32 * 30.6001) as i32;
            let day = (mjd as f32 - 14956.0 - val2 as f32 - val3 as f32) as i32;
            if m_prime == 14 || m_prime == 15 {
                k = 1;
            } else {
                k = 0;
            }
            let year = y_prime + k + 1900;
            let month = m_prime - 1  - (k * 12);
            let val4 = ((mjd as f32 + 2.0) / 7.0) as i32;
            let dw = (mjd + 2 - val4 * 7)as usize;

            let day_str = week[dw];
            let date_str = format!("{} {:02}/{:02}/{:04}", day_str, (day as u32).to_string(), (month as u32).to_string(), (year as u32).to_string());
            return date_str;
    }
    
    
    
    // *** DAB RADIO FUNCTIONS ***
    // fn open_dab(&mut self) {
    //     let cmd = make_cmd(0x01, &[(2, 0x02), (5, 0x09), (6, 0xF2)]);
    //     let _ = self.send(cmd);
    //     let cmd = make_cmd(0x081, &[(2, 0x00), (3, 23), (4, 0x00), (5, 0x01), (6, 0xF2), (7, 0x00), (8, 0x00), (9, 0x08), (10, 0x00), (11, 0xFE), (12, 0x01), (13, 0x00), (14, 0x00), (15, 0x00)]);
    //     let _ = self.send(cmd);
    //     // self.buffer_out[1] = 0x01;
    //     // self.buffer_out[2] = 0x02;
    //     // self.buffer_out[5] = 0x09;
    //     // self.buffer_out[6] = 0xF2;
    //     // self.hid_to_send(&self.buffer_out);
    //     // self.read_device(); // loop
    // }

    // fn scan(&mut self) {
    //     self.message_dab = "Scan clicked".to_owned();
    //     self.scan_loading = true;
    //     self.scan_command = true;
    //     if let Err(e) = self.test("capture_dab.bin") {
    //         eprintln!("Erreur de lecture de capture.bin : {e}");
    //     }
    // }

    // fn on_mono_dab_changed(&mut self) {
    //     self.message_dab = if self.mono_dab {
    //         "Stereo".to_owned()
    //     } else {
    //         "Mono".to_owned()
    //     };
    // }

    // fn on_mute_dab_changed(&mut self) {
    //     self.message_dab = if self.mute_dab {
    //         "Mute".to_owned()
    //     } else {
    //         "Sound".to_owned()
    //     };
    // }

    fn on_title_artist_changed(&mut self) {
        if self.title_artist {
            if let Some((left, right)) = self.dynamic_label.split_once(" - ") {
            self.artist = left.to_string();
            self.title = right.to_string();
            self.message_dab = String::from("Title and Artist are separate");
            } else {
                self.message_dab = String::from("Separation impossible");
            }
        } else {
            self.artist = String::from("");
            self.title = String::from(&self.dynamic_label);
            self.message_dab = String::from("Title and Artist are together");
        }
    }

    fn on_read(&mut self, buffer: &[u8]) {
        let function_to_run = u32::from(buffer[0]);
        match function_to_run {
            0x08 => {self.part_info(&buffer);},
            0x09 => {self.system_state(&buffer);},
            0x12 => {self.firmware_revision(&buffer);},
            0x32 => {self.fm_rsq_status(&buffer);},
            0x33 => {self.fm_acf_status(&buffer);},
            0x34 => {self.fm_rds_status(&buffer);},
            0x80 => {self.digital_service_list(&buffer);},
            0x84 => {self.get_digital_service_data(&buffer);},
            0xB2 => {self.dab_digigrad_status(&buffer);},
            0xB4 => {self.ensemble_info(&buffer);},
            0xBC => {self.dab_get_time(&buffer);},
            0xBD => {self.dab_get_audio_info(&buffer);},
            0xC0 => {self.dab_get_service_info(&buffer);},
            0xF0 => {self.tuning_for_new_ensemble();},
            0xFF => {self.service_list_not_available();},
            _ => (),
        }
    }

    fn part_info(&mut self, buffer: &[u8]) {
        let skyworks_part_number = u32::from(buffer[13]) * 256 + u32::from(buffer[12]);
        let microship_part_number = self.decode(&buffer[27..=38]);
        self.status2 = format!("{skyworks_part_number} / Si{microship_part_number}");
    }
    
    fn system_state(&mut self, buffer: &[u8]) {
        let product_name = self.decode(&buffer[10..=39]);
        self.status1 = format!("{product_name} connected");

        let image_system = u32::from(buffer[8]);
        match image_system {
            0 => {self.status3 = String::from("Bootloader is active");},
            1 => {
                self.status3 = String::from("FMHD is active");
            },
            2 => {
                self.status3 = String::from("DAB is active");
            },
            3 => {self.status3 = String::from("TDMB or data only DAB image is active");},
            4 => {self.status3 = String::from("FMHD is active");},
            5 => {self.status3 = String::from("AMHD is active");},
            6 => {self.status3 = String::from("AMHD Demod is active");},
            7 => {self.status3 = String::from("FMHD is active");},
            8 => {self.status3 = String::from("--");},
            9 => {self.status3 = String::from("DAB Demo is active");},
            _ => (),
        }
    }

    fn firmware_revision(&mut self, buffer: &[u8]) {
        let si_first_rev = u32::from(buffer[8]);
        let si_second_rev = u32::from(buffer[9]);
        let si_third_rev = u32::from(buffer[10]);
        let pic_first_rev = u32::from(buffer[16]);
        let pic_second_rev = u32::from(buffer[17]);
        let pic_third_rev = u32::from(buffer[18]);
        let firmware = format!("PIC Firmware revision : {pic_first_rev}.{pic_second_rev}.{pic_third_rev} - Si Firmware revision : {si_first_rev}.{si_second_rev}.{si_third_rev}");
        self.status4 = String::from(firmware);
    }

    fn digital_service_list(&mut self, buffer: &[u8]) {
        self.service_id = format!("0x{:02X}{:02X}{:02X}{:02X}",buffer[15], buffer[14], buffer[13], buffer[12]);
        // self.service_name = buffer[20..35].iter().map(|&b| b as char).collect();
        self.service_name = extract_text(&buffer, 20, 36).trim_end().to_string();
        self.component_id = format!("0x{:02X}{:02X}{:02X}{:02X}",buffer[39], buffer[38], buffer[37], buffer[36]);
        let new_service = Service {
                        service_name: self.service_name.clone(),
                        service_id: self.service_id.clone(),
                        component_id: self.component_id.clone(),
                        tune_index: self.tune_index.to_string(),
                        tune_frequency: self.tune_frequency.to_string(),
                        eid: self.eid.clone(),
                        component_label: self.component_label.clone(),
                        preset: String::from(""),
                    };
        self.new_services.push(new_service);
        if self.scan_command {
            self.nb_service_dab += 1;
            // println!("Nb service: {}", self.nb_service_dab);
            let index: usize = self.tune_index as usize;
            self.rows_scan[index].nb_services = self.nb_service_dab;
            self.total_services += 1;
            // println!("Nb total service: {}", self.total_services);
        }
    }

    fn dab_digigrad_status(&mut self, buffer: &[u8]) {
        self.tune_frequency = u32::from(buffer[19]) * 0x1000000 + u32::from(buffer[18]) * 0x10000 + u32::from(buffer[17]) * 0x100 + u32::from(buffer[16]);
        self.tune_index = u32::from(buffer[20]);
        // let freq: String = format!("{} {} {} {}",buffer[19], buffer[18], buffer[17], buffer[16] );
        // println!("{}", freq);
        // println!("Tune Frequency: {}", self.tune_frequency);
        // println!("Tune Index: {}", self.tune_index);
        if u32::from(buffer[27]) != self.jack_status {
            self.jack_status = u32::from(buffer[27]);
            match self.jack_status {
                0x00 => {
                    self.output_dab = String::from("Analog Output");
                }
                0x02 => {
                    self.output_dab = String::from("Optical Output");
                }
                0x03 => {
                    self.output_dab = String::from("");
                }
                _ => ()
            }
        }
        let buf = u32::from(buffer[10]);
        if buf < 128 {
            self.rssi_dab = buf & 0x3F as u32;
        } else {
            self.rssi_dab = buf - 256;
        }
        self.valid_dab = u32::from(buffer[9]) & 0x01;
        self.snr_dab = u32::from(buffer[11]);
        self.cnr_dab = u32::from(buffer[13]);
        self.fic_quality_dab = u32::from(buffer[12]);
        self.nb_service_dab = 0;

        // let command = u32::from(self.buffer_out[1]);
        // if command == 0x40 {
        if self.scan_command {
            println!("Scanning");
            // let index = self.tune_index.trim().parse::<u32>().unwrap_or(0);
            let scan_element: Scan = Scan {
                tune_index: self.tune_index,
                frequency: self.tune_frequency,
                rssi: self.rssi_dab,
                valid: self.valid_dab,
                nb_services: self.nb_service_dab,
            };
            self.rows_scan.push(scan_element);
            // self.scan_progress = f32::from(self.tune_index);
            self.scan_progress = (self.tune_index as f32) * 2.5;
            // println!("Tune Frequency: {}", self.tune_frequency);
            // println!("Tune Index: {}", self.tune_index);
            self.scanning = format!("Scanning: {} Mhz", self.tune_frequency);
            if self.tune_index == 39 {
                self.scanning = format!("Scanning complete");
                if self.total_services != 0 {
                    self.message_dab = String::from("Select a Service from the list");
                    self.nb_service_dab = self.total_services;

                } else {
                    self.message_dab = String::from("No available service");
                }
            }

        }

    }

    fn ensemble_info(&mut self, buffer: &[u8]) {
        self.eid = format!("0x{:02X}{:02X}",buffer[8] , buffer[8]);
        // self.component_label = buffer[10..25].iter().map(|&b| b as char).collect();
        self.component_label = extract_text(&buffer, 10, 25).trim_end().to_string();

    }

    fn tuning_for_new_ensemble(&mut self) {
        self.rssi_dab = 0;
        self.snr_dab = 0;
        self.cnr_dab = 0;
        self.fic_quality_dab = 0;
        self.bit_rate = 0;
        self.sample_rate = 0.0;
        self.ensemble_progress = 0.0;
        self.ensemble = true;

    }

    fn service_list_not_available(&mut self) {
        self.service_list_not_available = true;

    }

    // Audio Information
    fn dab_get_audio_info(&mut self, buffer: &[u8]) {
        if buffer.len() < 12 {
            self.audio_info = String::from("Buffer too short");
            return;
        }
        let bit_rate = u32::from(buffer[9]) * 256 + u32::from(buffer[8]);
        let sample_rate = (f32::from(buffer[11]) * 256.0 + f32::from(buffer[10])) / 1000.0;
        self.audio_info = format!("Bit Rate: {bit_rate} kbps - Sample Rate: {sample_rate} kHz");
    }

    // Date and Time
    fn dab_get_time(&mut self, buffer: &[u8]) {
        if buffer.len() < 15 {
            self.audio_info = String::from("Buffer too short");
            return;
        }
        let year:u32 = u32::from(buffer[9]) * 256 + u32::from(buffer[8]);
        let month:u32 = u32::from(buffer[10]);
        let day:u32 = u32::from(buffer[11]);
        let hour:u32 = u32::from(buffer[12]);
        let minute:u32 = u32::from(buffer[13]);
        let second:u32 = u32::from(buffer[14]);
        self.date_time = format!("Date: {:02}/{:02}/{:04} Time: {:02}:{:02}:{:02}", day, month, year, hour, minute, second);
    }

    // Service Information
    fn dab_get_service_info(&mut self, buffer: &[u8]) {
        if buffer.len() < 28 {
            self.audio_info = String::from("Buffer too short");
            return;
        }
        let current: Vec<u8> = buffer[12..=27].to_vec();
        self.current_service = self.decode(&current);
    }

    fn decode(&mut self, data: &[u8]) -> String {
        data.iter().map(|&b| DLS_ASCII[b as usize] as char).collect()
    }

    // fn dab_check_service_list(&mut self) {
    //     let buffer_in: Vec<u8> = vec! [0xFF, 0x81, 0x80, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x54, 0x53,
    //                      0x46, 0x20, 0x4A, 0x41, 0x5A, 0x5A, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20, 0x20,
    //                      0x00, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
    //     // Message "DAB ERROR" "Service List is not available !!!" "Check your antenna or start a new scan."
    //     if buffer_in[0] == 0xff {
    //         self.service_list_not_available = true;

    //     }
    // }

    // fn dab_loading_picture(&mut self) {

    // }

    // fn load_image(&mut self, ctx: &egui::Context) {
    //     match image::load_from_memory(&self.image_bytes) {
    //         Ok(img) => {
    //             let rgba = img.to_rgba8();
    //             let taille = [rgba.width() as usize, rgba.height() as usize];
    //             let color_image =
    //                 egui::ColorImage::from_rgba_unmultiplied(taille, rgba.as_raw());
    //             self.texture =
    //                 Some(ctx.load_texture("my_image", color_image, Default::default()));
    //             self.image_bytes.clear();
    //             std::fs::write("received_image.jpg", b"").unwrap();
    //         }
    //         Err(e) => eprintln!("Decoding impossible : {e}"),
    //     }
    // }

    fn load_image(&mut self, ctx: &egui::Context) {
    match image::load_from_memory(&self.image_bytes) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let taille = [rgba.width() as usize, rgba.height() as usize];
            let color_image =
                egui::ColorImage::from_rgba_unmultiplied(taille, rgba.as_raw());
            self.texture =
                Some(ctx.load_texture("my_image", color_image, Default::default()));
        }
        Err(e) => {
            eprintln!(
                "Decoding impossible ({} bytes received) : {e}",
                self.image_bytes.len()
            );
        }
    }
    // Dans tous les cas, on repart d'un buffer vide
    self.image_bytes.clear();
}

    fn get_digital_service_data(&mut self, buffer: &[u8]) {
        self.packet_index =  u32::from(buffer[6]);
        if self.packet_index == 0x00 {
            self.pad_data_type = u32::from(buffer[11]);
            match self.pad_data_type {
                0x80 => {
                    self.dls_type = u32::from(buffer[28]);
                    self.dls_length = u32::from(buffer[22]) - 3;
                    match self.dls_type {
                        0x00 => {
                            self.dynamic_label = String::from("");
                            if self.dls_length > 9 {
                                // self.dynamic_label = buffer[30..40].iter().map(|&b| b as char).collect();
                                self.dynamic_label = extract_text(&buffer, 30, 40).trim_end().to_string();
                                self.dls_length = self.dls_length - 10;
                            } else {
                                let length: usize = (self.dls_length as usize) + 30 ;
                                // self.dynamic_label = buffer[30..length].iter().map(|&b| b as char).collect();
                                self.dynamic_label = extract_text(&buffer, 30, length).trim_end().to_string();
                            }
                        },
                        0x80 => {
                            self.dynamic_label = String::from("");
                            if self.dls_length > 9 {
                                // self.dynamic_label = buffer[30..40].iter().map(|&b| b as char).collect();
                                self.dynamic_label = extract_text(&buffer, 30, 40).trim_end().to_string();
                                self.dls_length = self.dls_length - 10;
                            } else {
                                let length: usize = (self.dls_length as usize) + 30;
                                // self.dynamic_label = buffer[30..length].iter().map(|&b| b as char).collect();
                                self.dynamic_label = extract_text(&buffer, 30, length).trim_end().to_string();
                            }
                        },
                        0x12 => {
                            let title_len: usize;
                            let artist_len: usize;
                            let artist_index: usize;
                            if (u32::from(buffer[33]) != 0x00 ) && (u32::from(buffer[35]) != 0x00) && (u32::from(buffer[36]) != 0x00) {
                                title_len = usize::from(buffer[33]) + 1;
                                artist_len = usize::from(buffer[36]) + 1;
                                artist_index = usize::from(buffer[35]);
                                let stop:usize =  artist_index + artist_len;
                                let title = &self.dynamic_label[0..title_len];
                                let artist = &self.dynamic_label[artist_index..stop];
                                self.title = format!(" {title}");
                                self.artist = format!(" {artist}");
                            } else {
                                let artist_title = &self.dynamic_label;
                                self.title = format!(" ");
                                self.artist = format!(" {artist_title}");
                            }
                        },
                        0x92 => {
                            let title_len: usize;
                            let artist_len: usize;
                            let artist_index: usize;
                            if (u32::from(buffer[33]) != 0x00 ) && (u32::from(buffer[35]) != 0x00) && (u32::from(buffer[36]) != 0x00) {
                                title_len = usize::from(buffer[33]) + 1;
                                artist_len = usize::from(buffer[36]) + 1;
                                artist_index = usize::from(buffer[35]);
                                let stop:usize =  artist_index + artist_len;
                                let title = &self.dynamic_label[0..title_len];
                                let artist = &self.dynamic_label[artist_index..stop];
                                self.title = format!(" {title}");
                                self.artist = format!(" {artist}");
                            } else {
                                let artist_title = &self.dynamic_label;
                                self.title = format!("  ");
                                self.artist = format!(" {artist_title}");
                            }
                        },
                        _ => (),
                    }
                },
                0x7C => {
                    self.mot_sls_type = u32::from(buffer[28]);
                    self.sls_length = u32::from(buffer[35]) * 256 + u32::from(buffer[36]);
                    match self.mot_sls_type {
                        0x73 => {
                            self.picture_name = String::from("");
                        },
                        0x74 => {
                            // let result = String::from("");
                            // let result: Vec<u8> = Vec::new();
                            // let mut result: Vec<u8> = Vec::with_capacity(1024);
                            // self.image_bytes.clear();
                            self.index_image = 0;
                            if self.image_start {
                                self.index_image = u32::from(buffer[31]) + 1;
                                for it in 37..40 {
                                    // result.push(buffer[it]);
                                    self.image_bytes.push(buffer[it]);
                                }
                                self.sls_length -= 3;
                            }
                        },
                        _ => (),
                    }
                },
                _ => (),
            }
        } else {
            self.pay_load_length = u32::from(buffer[7]);
            match self.pad_data_type {
                0x80 => {
                    if self.pay_load_length > 1 {
                        match self.dls_type {
                            0x00 => {
                                if self.dls_length > 32 {
                                    // let suffix: String = buffer[8..40].iter().map(|&b| b as char).collect();
                                    let suffix = extract_text(&buffer, 8, 40).trim_end().to_string();
                                    self.dynamic_label.push_str(&suffix);
                                    self.dls_length -= 32;
                                } else {
                                    let length: usize = (self.dls_length + 8) as usize;
                                    // let suffix: String = buffer[8..length].iter().map(|&b| b as char).collect();
                                    let suffix = extract_text(&buffer, 8, length).trim_end().to_string();
                                    self.dynamic_label.push_str(&suffix);
                                }
                            },
                            0x80 => {
                                if self.dls_length > 32 {
                                    // let suffix: String = buffer[8..40].iter().map(|&b| b as char).collect();
                                    let suffix = extract_text(&buffer, 8, 40).trim_end().to_string();
                                    self.dynamic_label.push_str(&suffix);
                                    self.dls_length -= 32;
                                } else {
                                    let length: usize = (self.dls_length + 8) as usize;
                                    // let suffix: String = buffer[8..length].iter().map(|&b| b as char).collect();
                                    let suffix = extract_text(&buffer, 8, length).trim_end().to_string();
                                    self.dynamic_label.push_str(&suffix);
                                }
                            }
                            _ => (),
                        }
                    }
                },
                0x7C => {
                    if self.pay_load_length > 2 {
                        match self.mot_sls_type {
                            0x73 => {
                                // self.picture_name = buffer[20..28].iter().map(|&b| b as char).collect();
                                self.picture_name = extract_text(&buffer, 20, 28).trim_end().to_string();
                                if self.picture_name != "" {
                                    // self.dab_loading_picture().
                                    // ("Picture name: {}", self.picture_name);
                                    self.image_start = false;
                                    // self.debug_bytes();
                                    std::fs::write("received_image.jpg", &self.image_bytes).unwrap();

                                    self.new_image_ready = true;
                                }
                                self.image_start = true;
                            },
                            0x74 => {
                                if self.image_start {
                                    // let mut result: Vec<u8> = Vec::with_capacity(1024);
                                    // self.image_bytes.clear();
                                    // std::fs::write("recu.jpg", b"").unwrap();
                                    if self.sls_length > 32 {
                                        for it in 8..40 {
                                            // result.push(buffer[it]);
                                            self.image_bytes.push(buffer[it]);
                                        }
                                        self.sls_length -= 32;
                                    } else {
                                        let length: usize = self.sls_length as usize + 8;
                                        for it in 8..length {
                                            // result.push(buffer[it]);
                                            self.image_bytes.push(buffer[it]);
                                        }
                                    }
                                }
                            },
                             _ => (),
                        }
                    }
                },
                _ => (),
            }
        }
    }

    // fn soft_labels_artist_title(&mut self) {
    //     if let Some((left, right)) = self.dynamic_label.split_once(" - ") {
    //         self.title = left.to_string();
    //         self.artist = right.to_string();
    //     }
    //     }

    // fn debug_bytes(&mut self) {
    //     let n = self.image_bytes.len();
    //     println!("Taille du vecteur : {n} octets");

    //     let debut = &self.image_bytes[..n.min(32)];
    //     let fin = &self.image_bytes[n.saturating_sub(16)..];

    //     println!("Début : {}", debut.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "));
    //     println!("Fin   : {}", fin.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" "));
    // }

}

impl Default for MyApp {
    fn default() -> Self {
        let stations = match load_stations("stations_new.json") {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Failed to load stations_new.json: {e}");
                Vec::new() // ou vec![] avec quelques presets par défaut
            }
        };
        let services = match load_services("services_new.json") {
            Ok(p) => p,
            Err(e) => {
                eprintln!("Failed to load services_new.json: {e}");
                Vec::new() // ou vec![] avec quelques presets par défaut
            }
        };
        Self { 
            hid: None,
            status: "No connected".into(),
            rx_count: 0,
            last_report: Vec::new(),
            // buffer_out: vec![0; 40],
            stations,
            // station_name: String::new(),
            // preset_name:  String::from(""),
            services,
            selected_service: None,
            service_name: String::new(),
            page: Page::FmRadio,
            threshold: 17,
            selected_station: None,
            device: String::from("USB HID Device"),
            status1: String::from("Tuner not connected"),
            status2: String::from(""),
            status3: String::from("No active"),
            status4: String::from(""),
            on_fm: false,
            frequency: 89.6,  // Inter
            program_id: String::from(""),
            program_type: String::from(""),
            ps1: String::from("  "),
            ps2: String::from("  "),
            ps3: String::from("  "),
            ps4: String::from("  "),
            program_service: String::from(""),
            date: String::from("00/00/0000"),
            time: String::from("00:00:00"),
            rta: vec!["    ".to_string(); 16],
            rtb: vec!["    ".to_string(); 16],
            text_a:  String::from(""),
            text_b:  String::from(""),
            di: String::from(""),
            stereo: String::from(""),
            head: String::from(""),
            compressed: String::from(""),
            dynamic: String::from(""),
            ta : true,
            tp : true,
            ms : true,
            rssi: 0,
            snr: 0,
            multipath: 0,
            stereo_blend: 0,
            frequency_offset: 0,
            // soft_mute: 0,
            high_cut: 0.0,
            soft_mute_attenuation: 0,
            mono_fm: false,
            mute_fm: false,
            output: String::from(""),
            volume: 0,
            emphasis:  String::from("Europe"),
            show_settings: false,
            dark_mode: false,
            selected_page:  String::from(""),
            message: String::from("FM"),
            // DAB
            on_dab: false,
            new_services: Vec::with_capacity(60),
            service_list_not_available: false,
            // service: String::from(""),
            tune_frequency: 0,
            tune_index: 0,
            component_label: String::from(""),
            eid: String::from(""),
            service_id: String::from(""),
            component_id: String::from(""),
            path_image: String::from("C:/Users/alain/Documents/Rust/radio3/src/assets/dab_default.jpg"),
            index_image: 0,
            picture_name: String::from("Name of this picture"),
            current_service: String::from("DAB+"),
            date_time: String::from("Date: 0000/00/00 Time: 00:00:00"),
            title: String::from(""),
            artist: String::from(""),
            title_artist: false,
            nb_service_dab: 0,
            valid_dab: 0,
            rssi_dab: 0,
            snr_dab: 0,
            cnr_dab: 0,
            fic_quality_dab: 0,
            jack_status: 0,
            mono_dab: false,
            mute_dab: false,
            output_dab: String::from("Analogic output"),
            message_dab: String::from("DAB+"),
            bit_rate: 0,
            sample_rate: 0.0,
            audio_info: String::from("Bit Rate: 0 kbps - Sample Rate: 00.0 kHz"),
            image_bytes: Vec::with_capacity(IMAGE_SIZE),
            texture: None,
            image_start: false,
            new_image_ready: false,
            dls_type: 0,
            dls_length: 0,
            dynamic_label: String::from(""),
            pad_data_type: 0,
            pay_load_length:0,
            mot_sls_type:0,
            sls_length: 0,
            packet_index: 0,
            // submitted: true,
            scan_loading: false,
            // Scan
            rows_scan: Vec::with_capacity(NB_ROW),
            scan_command: false,
            scanning: String::from("Scanning ... "),
            scan_progress: 0.0,
            total_services: 0,

            // Ensemble Window
            ensemble: false,
            ensemble_progress: 0.0,
        }
    }
}

impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {

        let reports: Vec<Vec<u8>> = self
            .hid
            .as_ref()
            .map(|h| h.resp_rx.try_iter().collect())
            .unwrap_or_default();
        for resp in reports {
            self.rx_count += 1;
            // self.handle_report(&resp);
            self.on_read(&resp);
        }

        self.setup_theme(ui.ctx());
        let panel_frame = 
            egui::Frame::side_top_panel(ui.style()).inner_margin(egui::Margin::symmetric(16, 12));

// TOP PANEL
        egui::Panel::top("top_panel")
            .exact_size(50.0)
            .frame(panel_frame)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("FM and DAB+ Radio");
                    ui.separator();
                    ui.label("Select your radio.");
                });
            });

// BOTTOM PANEL
        egui::Panel::bottom("bottom_panel")
            .frame(panel_frame)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(&self.device);
                        ui.add_space(20.0);
                        ui.label(&self.status1);
                        ui.add_space(20.0);
                        ui.label(&self.status2);
                        ui.add_space(20.0);
                        ui.label(&self.status3);
                        ui.add_space(20.0);
                        ui.label(&self.status4);
                    });
                });
            });
// LEFT PANEL
        egui::Panel::left("left_panel")
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(10.0);
                ui.heading("Navigation");
                ui.separator();
                ui.add_space(20.0);
                ui.selectable_value(&mut self.page, Page::FmRadio, "FM Radio");
                ui.selectable_value(&mut self.page, Page::DabRadio, "DAB+ Radio");
                ui.add_space(100.0);
                if ui.button("Settings").clicked() {
                    self.show_settings = true;
                }
            });

// MAIN CONTENT WINDOW
        egui::CentralPanel::default().show(ui, |ui| match self.page {
            Page::FmRadio => self.page1_ui(ui),
            Page::DabRadio => self.page2_ui(ui),
        });

// SETTINGS WINDOW
        if self.show_settings {
            egui::Window::new("Settings")
            .collapsible(false)
            .open(&mut self.show_settings)
            .show(ui, |ui| {
                ui.add_space(10.0);
                ui.checkbox(&mut self.dark_mode, "Dark mode");
                ui.add_space(20.0);
                ui.label(format!(
                    "Dark Mode {}",
                    if self.dark_mode {
                        "Enabled"
                    } else {
                        "Disabled"
                    }
                ));
            });
        }

    // SCAN WINDOW
        if self.scan_loading {
            egui::Window::new("Scan")
            .collapsible(false)
            .show(ui, |ui| {
                ui.add_space(FIELD_MARGIN);
                ui.horizontal(|ui| {
                    let scan_progress_str = self.scan_progress.to_string();
                    ui.add(egui::ProgressBar::new(self.scan_progress as f32 / 100.0)
                    .show_percentage()
                    .desired_width(200.0)
                    .text(format!("Scan : {scan_progress_str} %"))
                    );
                    let mut scanning_ref: &str = &self.scanning;
                    ui.add(
                        egui::TextEdit::singleline(&mut scanning_ref)
                        .desired_width(100.0),
                    );
                    ui.label("Total number of services: ");
                    let mut total_services_ref: &str = &self.total_services.to_string();
                    ui.add(
                        egui::TextEdit::singleline(&mut total_services_ref)
                        .desired_width(100.0),
                    );
                });

                // tab Tune Index, Frequency, Rssi, Valid, Nb Services
                TableBuilder::new(ui)
                    .striped(true)
                    .resizable(true)
                    .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                    .column(Column::auto().at_least(80.0))   // tune_index
                    .column(Column::auto().at_least(100.0))  // frequency
                    .column(Column::auto().at_least(80.0))   // rssi
                    .column(Column::auto().at_least(60.0))   // valid
                    .column(Column::remainder())
                    .header(24.0, |mut header| {
                        header.col(|ui| { ui.strong("Tune Index"); });
                        header.col(|ui| { ui.strong("Freq. (MHz)"); });
                        header.col(|ui| { ui.strong("RSSI"); });
                        header.col(|ui| { ui.strong("Valid"); });
                        header.col(|ui| { ui.strong("Nb Services"); });
                    })
                    .body(|body| {
                        body.rows(20.0, self.rows_scan.len(), |mut row| {
                            let this_row = &self.rows_scan[row.index()];
                            let this_tune_index = &this_row.tune_index;
                            let this_frequency = &this_row.frequency;
                            let this_rssi = &this_row.rssi;
                            let this_valid = &this_row.valid;
                            let this_nb_services = &this_row.nb_services;
                            row.col(|ui| { ui.label(this_tune_index.to_string()); });
                            row.col(|ui| { ui.label(this_frequency.to_string()); });
                            row.col(|ui| { ui.label(this_rssi.to_string()); });
                            row.col(|ui| { ui.label(this_valid.to_string()); });
                            row.col(|ui| { ui.label(this_nb_services.to_string()); });
                        });
                    });

                if ui.button("Close Scan").clicked() {
                    self.rows_scan.clear();
                    self.scan_loading = false;
                    self.scan_command = false;
                    // ui.label("Scan closed");
                }
                if ui.button("Save Services List and Close Scan").clicked() {
                    if let Err(e) = self.save_services(&self.new_services) {
                        eprintln!("Recording error: {e}");
                    }
                    self.rows_scan.clear();
                    self.scan_loading = false;
                    self.scan_command = false;
                }
            });
        }
// SERVICE LIST NOT AVAILABLE WINDOW
        if self.service_list_not_available {
            egui::Window::new("DAB+ ERROR")
            .collapsible(false)
            .show(ui.ctx(), |ui| {
                ui.label("Service List is not available !!!");
                ui.label("Check your antenna or start a new scan.");

                if ui.button("Close").clicked() {
                    self.service_list_not_available = false;
                }
            });
        }
// ENSEMBLE WINDOW
        if self.ensemble {
            egui::Window::new("New ensemble")
            .collapsible(false)
            .show(ui.ctx(), |ui| {
                ui.add_space(FIELD_MARGIN);
                ui.horizontal(|ui| {
                    ui.label("Tuning for a new ensemble");
                    let ensemble_progress_str = self.ensemble_progress.to_string();
                    ui.add(egui::ProgressBar::new(self.ensemble_progress as f32 / 100.0).show_percentage()
                    .desired_width(200.0)
                    .text(format!(": {ensemble_progress_str} %"))
                    );

                    if ui.button("Close").clicked() {
                        self.ensemble = false;
                    }
                });
            });
        }
    }
}

impl MyApp {
    fn handle_report(&mut self, resp: &[u8]) {
        // Reprenez ici la fonction qui traitait votre buffer IN simulé.
        self.last_report = resp.to_vec();
    }
}

impl Drop for MyApp {
    fn drop(&mut self) {
        self.send(make_cmd(0x00, &[(4, 0x03), (5, 0xF0)]));
        // laisse au thread le temps d'écrire la commande avant la fin du process
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn main() -> Result<(), eframe::Error> {

    // Icône embarquée dans l'exécutable (PNG, idéalement 256x256)
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("assets/dab_red.png"))
        .expect("Invalid PNG icon");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("My Radio FM and DAB+")      // titre de la fenêtre
            .with_icon(icon)                // icône de la fenêtre
            .with_app_id("my-application") // utile sous Linux/Wayland
            .with_inner_size([900.0, 900.0]),
        ..Default::default()
    };

    eframe::run_native(
        "My Radio FM and DAB+",
        options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            // Ok(Box::new(MyApp::default()))
            Ok(Box::new(MyApp::new(cc)))
        }),
    )

}

