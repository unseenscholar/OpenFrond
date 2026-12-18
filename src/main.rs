#![cfg_attr(
    all(feature = "desktop", not(debug_assertions)),
    windows_subsystem = "windows"
)]

#[cfg(feature = "desktop")]
mod app;
mod config;
#[cfg(feature = "desktop")]
mod editor;
mod latex;
mod pdf_writer;
#[cfg(feature = "desktop")]
mod preview;
mod project;
mod typesetter;
#[cfg(feature = "desktop")]
mod ui;
mod web;

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }

    if args.get(1).map(|s| s.as_str()) == Some("build") {
        run_cli_build(&args[2..]);
        return;
    }

    let force_web = !cfg!(feature = "desktop") || args.iter().any(|a| a == "--web");

    if force_web {
        let mut bind_addr = "127.0.0.1:8080".to_string();
        let mut project_dir: Option<PathBuf> = None;
        let mut open_browser = false;
        let mut auth_token: Option<String> = None;

        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--bind" if i + 1 < args.len() => {
                    bind_addr = args[i + 1].clone();
                    i += 2;
                }
                "--port" if i + 1 < args.len() => {
                    bind_addr = format!("127.0.0.1:{}", args[i + 1]);
                    i += 2;
                }
                "--project" if i + 1 < args.len() => {
                    project_dir = Some(PathBuf::from(&args[i + 1]));
                    i += 2;
                }
                "--token" if i + 1 < args.len() => {
                    auth_token = Some(args[i + 1].clone());
                    i += 2;
                }
                "--open" => {
                    open_browser = true;
                    i += 1;
                }
                _ => i += 1,
            }
        }

        if let Err(err) = web::run_blocking_server(&bind_addr, project_dir, auth_token, open_browser) {
            eprintln!("OpenFrond WebUI server error: {}", err);
            std::process::exit(1);
        }
        return;
    }

    #[cfg(feature = "desktop")]
    {
        let native_options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("OpenFrond 1.0 — Standalone WYSIWYG LaTeX Studio")
                .with_inner_size([1480.0, 920.0])
                .with_min_inner_size([960.0, 600.0]),
            ..Default::default()
        };

        if let Err(err) = eframe::run_native(
            "OpenFrond",
            native_options,
            Box::new(|cc| Ok(Box::new(app::OpenFrondApp::new(cc)))),
        ) {
            eprintln!("Failed to launch OpenFrond desktop UI: {}", err);
            std::process::exit(1);
        }
    }
}

fn run_cli_build(args: &[String]) {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut paper = config::PaperSize::A4;
    let mut font_pt = 11.0_f32;
    let mut margin_pt = 64.0_f32;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--output" if i + 1 < args.len() => {
                output = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--paper" if i + 1 < args.len() => {
                paper = match args[i + 1].to_ascii_lowercase().as_str() {
                    "letter" => config::PaperSize::Letter,
                    "slides16x9" | "16:9" | "slides" => config::PaperSize::Slides16x9,
                    _ => config::PaperSize::A4,
                };
                i += 2;
            }
            "--margin" if i + 1 < args.len() => {
                margin_pt = match args[i + 1].to_ascii_lowercase().as_str() {
                    "compact" => 40.0,
                    "wide" => 84.0,
                    _ => 64.0,
                };
                i += 2;
            }
            "--font" if i + 1 < args.len() => {
                if let Ok(v) = args[i + 1].parse::<f32>() {
                    font_pt = v.clamp(8.0, 18.0);
                }
                i += 2;
            }
            other if !other.starts_with('-') && input.is_none() => {
                input = Some(PathBuf::from(other));
                i += 1;
            }
            _ => i += 1,
        }
    }

    let Some(in_path) = input else {
        eprintln!("Usage: openfrond build <input.tex> [-o <output.pdf>] [--paper a4|letter|slides16x9]");
        std::process::exit(1);
    };
    let out_path = output.unwrap_or_else(|| in_path.with_extension("pdf"));
    let src = match std::fs::read_to_string(&in_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to read {}: {}", in_path.display(), e);
            std::process::exit(1);
        }
    };

    let mut bibs = Vec::new();
    if let Some(parent) = in_path.parent() {
        if let Ok(rd) = std::fs::read_dir(parent) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) == Some("bib") {
                    if let Ok(raw) = std::fs::read_to_string(&p) {
                        bibs.extend(latex::bibtex::parse_bibtex(&raw));
                    }
                }
            }
        }
    }

    let doc = latex::parser::parse_latex(&src);
    let pages = typesetter::typeset_document_with_options(&doc, &bibs, paper, font_pt, margin_pt);
    let pdf = pdf_writer::write_pdf_bytes(&pages);
    if let Err(e) = std::fs::write(&out_path, &pdf) {
        eprintln!("Failed to write {}: {}", out_path.display(), e);
        std::process::exit(1);
    }
    println!(
        "Built {} ({} page(s), {} bytes)",
        out_path.display(),
        pages.len(),
        pdf.len()
    );
}

fn print_help() {
    println!(
        "OpenFrond 1.0 — Standalone WYSIWYG LaTeX Studio (Windows, Linux, Android Termux)\n\
         Usage:\n\
           openfrond                          Launch desktop GUI (or WebUI on Termux/headless builds)\n\
           openfrond --web [OPTIONS]          Serve touch-friendly WebUI + PWA over HTTP\n\
           openfrond build <in.tex> [-o out.pdf] [--paper a4|letter|slides16x9] [--margin compact|standard|wide]\n\n\
         WebUI Options:\n\
           --bind <HOST:PORT>                 Bind address (default: 127.0.0.1:8080)\n\
           --port <PORT>                      Shortcut for 127.0.0.1:<PORT>\n\
           --project <DIR>                    Project folder for opening/saving .tex files\n\
           --token <SECRET>                   Optional bearer/query token for LAN/server protection\n\
           --open                             Automatically open the WebUI URL in your browser\n"
    );
}
