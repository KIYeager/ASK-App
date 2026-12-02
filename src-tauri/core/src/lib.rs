//! ASK Desktop: alles ohne Fenster. Jedes Modul entspricht einer Datei aus der früheren
//! Electron-App (src/main/<name>.js); die Begründungen stehen in docs/ENTSCHEIDE.md.
//! Das Fenster, die Webansichten und Windows-Dialoge liefert die Tauri-Hülle (src-tauri/src)
//! über die Schnittstelle in host.rs.

#![recursion_limit = "256"] // grosser Zustand in app.rs (json!)

pub mod util;
pub mod host;
pub mod build_dir;
pub mod paths;
pub mod settings;
pub mod safe;
pub mod secrets;
pub mod doh;

// Welle 1: Module ohne Abhängigkeiten untereinander
pub mod approvals;
pub mod vorlagen;
pub mod folders;
pub mod cleanup;
pub mod lowlabel;
pub mod portable;
pub mod python;
pub mod ooxml;
pub mod office;
pub mod attachments;
pub mod snapshot;
pub mod askapi;
pub mod review;
pub mod usage;
pub mod web;
pub mod memory;
pub mod skills;
pub mod catalog;
pub mod history;
pub mod memorytools;
pub mod plantools;
pub mod workspace;
pub mod github;
pub mod gittransport;
pub mod gitaccounts;
pub mod gitlab;
pub mod servers;
pub mod terminal;
pub mod updater;

// Welle 2
pub mod sources;
pub mod tools;
pub mod bild;
pub mod helpers;
pub mod hooks;
pub mod groups;
pub mod modes;
pub mod diff;
pub mod trash;
pub mod schedule;
pub mod autostart;
pub mod knowledge;
pub mod extensions;
pub mod groupapp;
pub mod shared;
pub mod visual;
pub mod uiblocks;
pub mod docx;
pub mod docs;
pub mod docsync;
pub mod msgraph;
pub mod asktools;
pub mod chatsync;

// Welle 3
pub mod agent;
pub mod winplace;
pub mod app;
