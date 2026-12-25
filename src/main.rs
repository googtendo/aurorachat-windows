#![windows_subsystem = "windows"]
use eframe::egui;
use egui::{ScrollArea, scroll_area::ScrollBarVisibility};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;
use std::env;

fn on_data(data: &[u8], messages: &str) -> String {
    let msg = String::from_utf8_lossy(data);
    let mut returnstr: String = messages.to_owned();
    for line in msg.split("\n").collect::<Vec<_>>() {
        if line.starts_with("msg") && line.split("|").count() == 6 {
            let parts = line.split('|').collect::<Vec<_>>();
            let platform = urldecode(parts[4]);
            let formatted_msg = if platform.is_empty() {
                format!("<{}>: {}", parts[1], urldecode(parts[2]))
            } else {
                format!("({}) <{}>: {}", platform, parts[1], urldecode(parts[2]))
            };
            returnstr = returnstr + "\n" + &formatted_msg;
        }
    }
    return returnstr;
}

fn urldecode(s: &str) -> String {
    let mut res = String::new();
    let mut iter = s.chars();

    while let Some(c) = iter.next() {
        if c == '%' {
            let left = iter.next();
            let right = iter.next();
            match (left, right) {
                (Some(l), Some(r)) => {
                    let byte = u8::from_str_radix(&format!("{}{}", l, r), 16).unwrap();
                    res += &(byte as char).to_string();
                }
                _ => panic!(),
            }
        } else {
            res += &c.to_string();
        }
    }
    return res;
}

fn main() -> eframe::Result {
    let args: Vec<String> = env::args().collect();
    let mut stream = TcpStream::connect("144.217.26.87:7070").expect("Failed to connect...");
    if args.len() > 1 {
        println!("Connecting to {}", args[1]);
        stream = TcpStream::connect(&args[1]).expect("Failed to connect...");
    } else {
        println!("No custom address provided, using: 144.217.26.87:7070");
    }

    println!("Connected!");
    println!("Welcome to AuroraChat Windows!");
    let mut buffer = [0u8; 2048];
    let mut screen: u8 = 0;

    // hello
    match stream.read(&mut buffer) {
        Ok(0) => {
            println!("Server closed the connection.");
            return Ok(());
        }
        Ok(_)=>{}
        Err(_) => {
            println!("Failed to read, Is the server down?");
            screen = 2;
        }
    }

    let _ = stream.write_all(b"platform|rust|\n");

    // spawn thread for reading
    let mut stream_clone = stream.try_clone().expect("Failed to clone stream.");
    let messages = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let messages_thread = messages.clone();
    thread::spawn(move || {
        let mut buf = [0u8; 2048];
        loop {
            match stream_clone.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let new_msg = on_data(&buf[..n], &messages_thread.lock().unwrap());
                    *messages_thread.lock().unwrap() = new_msg;
                }
                Err(_) => break,
            }
        }
    });
    
    let mut username: String = String::new();
    let mut password: String = String::new();
    let mut message: String = String::new();
    let mut channel: String = "general".to_string();
    let options = eframe::NativeOptions::default();
    eframe::run_ui_native("AuroraChat Windows", options, move |ctx, _frame| {
        ctx.set_visuals(egui::Visuals::dark());
        egui_extras::install_image_loaders(ctx);
        egui::CentralPanel::default().show(ctx, |ui| {
            if screen == 0 {
                ui.heading("login/signup");
                ui.add(egui::TextEdit::singleline(&mut username).desired_width(256.0).hint_text("Username"));
                ui.add(egui::TextEdit::singleline(&mut password).desired_width(256.0).hint_text("Password").password(true));
                ui.horizontal(|ui| {
                    if ui.button("Log In").clicked() {
                        let _ = stream.write_all(&format!("login|{}|{}|\njoin|general|\nhistory|\n", username, password).into_bytes());
                        screen = 1
                    }
                    if ui.button("Sign Up").clicked() {
                        let _ = stream.write_all(&format!("register|{}|{}|\njoin|general|\nhistory|\n", username, password).into_bytes());
                        screen = 1
                    }
                });
            } else if screen == 1 {
                ui.horizontal(|ui| {
                    ui.heading("#");
                    let textedit = ui.add(egui::TextEdit::singleline(&mut channel).desired_width(256.0));
                    if textedit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && channel != "" {
                        // change channel
                        let _ = stream.write_all(b"part|\n");
                        *messages.lock().unwrap() = String::new();
                        let _ = stream.write_all(&format!("join|{}|\nhistory|", channel).into_bytes());
                    }
                });
                let input_height = ui.spacing().interact_size.y + ui.spacing().item_spacing.y * 2.0;
                ScrollArea::vertical()
                    .auto_shrink(false)
                    .max_height(ui.available_height() - input_height)
                    .scroll_bar_visibility(ScrollBarVisibility::default())
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.with_layout(
                            egui::Layout::top_down(egui::Align::LEFT).with_cross_justify(true),
                            |ui| {
                                let message_text = messages.lock().unwrap().clone();
                                for line in message_text.lines() {
                                    if let Some((sender, content)) = line.split_once(": ") {
                                        if (content.starts_with("http://") || content.starts_with("https://")) && content.contains("/embeds/")
                                        {
                                            ui.add_space(8.0);
                                            ui.group(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.label(sender);
                                                    ui.add_space(4.0);
                                                    let image_url = format!("{content}?format=embed.gif");
                                                    ui.add(
                                                        egui::Image::new(image_url)
                                                        .fit_to_original_size(1.0)
                                                        .max_size(egui::vec2(700.0, 600.0))
                                                    );
                                                });
                                            });

                                            ui.add_space(8.0);
                                        } else {
                                            ui.colored_label(egui::Color32::WHITE, line);
                                        }
                                    } else {
                                        ui.colored_label(egui::Color32::WHITE, line);
                                    }
                                }
                            },
                        );
                    });

                let textedit = ui.add(egui::TextEdit::singleline(&mut message).desired_width(f32::INFINITY));
                if textedit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !message.is_empty() {
                    let _ = stream.write_all(format!("msg|{}", message).as_bytes());
                    message.clear();
                }
            } else if screen == 2 {
                ui.heading("error reading server data");
                ui.label("the server may be down or unreachable.");
                ui.label("you can connect to a custom server by including the server's ip as an argument in the command line:\n");
                ui.code("aurorachat-windows.exe (server ip here):7070");
            }
        });
    })
}
