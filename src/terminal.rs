use rodio::{OutputStream, Sink};
use rustyline::{CompletionType, Config, Editor};
use rustyline::error::ReadlineError;
use tokio::sync::mpsc::{self, Sender, Receiver};
use std::sync::{Arc, Mutex};
use crate::backend::AudioCommand;
use crate::backend::player_thread;
use crate::helpers;
use std::io::{stdout, Write};
use std::path::PathBuf;
use crossterm::{
    cursor,
    terminal::{Clear, ClearType},
    QueueableCommand,
    ExecutableCommand,
};

fn parse_command(line: &str) -> Option<AudioCommand> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }

    let (name, args) = line
        .split_once(char::is_whitespace)
        .map_or((line, ""), |(name, args)| (name, args.trim_start()));

    match name.to_ascii_lowercase().as_str() {
        "exit" => Some(AudioCommand::Exit),
        "stop" => Some(AudioCommand::Stop),
        "pause" => Some(AudioCommand::Pause),
        "play" => Some(AudioCommand::Play(
            if args.is_empty() { None } else { Some(args.to_owned()) },
        )),
        "shuffle" => Some(AudioCommand::Shuffle),
        "skip" => Some(AudioCommand::Skip),
        "queue" => Some(AudioCommand::Queue(args.to_owned())),
        "volume" => Some(AudioCommand::VolumeChanger(
            args.split_whitespace()
                .map(str::to_ascii_lowercase)
                .collect(),
        )),
        "loop" => Some(AudioCommand::SetLoop(
            if args.is_empty() {
                None
            } else {
                Some(args.to_ascii_lowercase())
            },
        )),
        "restart" => Some(AudioCommand::Restart),
        "back" => Some(AudioCommand::Back),
        "mute" => Some(AudioCommand::Mute),
        "unmute" => Some(AudioCommand::Unmute),
        "help" => Some(AudioCommand::Help),
        "speed" => Some(AudioCommand::SetSpeed(
            args.split_whitespace()
                .map(str::to_ascii_lowercase)
                .collect(),
        )),
        other => Some(AudioCommand::Unrecognized(other.to_owned())),
    }
}

pub async fn terminal_main(default_path:String) -> Result<(), ReadlineError>{
    let main_path = PathBuf::from(default_path).to_string_lossy().into_owned();
    let main_path_clone = main_path.clone();
    let (tx, rx) : (Sender<AudioCommand>, Receiver<AudioCommand>) = mpsc::channel(32);
    let (txx,mut rxx):(Sender<Option<String>>, Receiver<Option<String>>) = mpsc::channel(32);
    let (_stream, stream_handle) = OutputStream::try_default().unwrap();
    let stream_handle = Arc::new(Mutex::new(stream_handle));
    let sink = Arc::new(Mutex::new(Sink::try_new(&stream_handle.lock().unwrap()).unwrap()));
    let audio_handle = tokio::spawn({
        let stream_handle = stream_handle.clone();
        let sink = sink.clone();
        async move {
            player_thread(rx, txx, stream_handle, sink, main_path_clone).await;
        }
    });
    let printer_task = tokio::spawn(async move {
        while let Some(response) = rxx.recv().await {
            match response {
                Some(s) => {
                    if !s.is_empty() && s != *"  "{
                        let mut lines_iter = s.split('\n').enumerate().peekable();
                        while let Some((_, message)) = lines_iter.next(){
                            println!();
                            stdout().execute(cursor::SavePosition).unwrap();
                            stdout()
                                .queue(cursor::MoveUp(1)).unwrap()
                                .queue(Clear(ClearType::CurrentLine)).unwrap();
                            println!("{}", message);
                            stdout().execute(cursor::RestorePosition).unwrap();
                        }
                        if lines_iter.peek().is_none(){
                            print!(">>");
                        }
                        stdout().flush().unwrap();
                    }
                },
                None=> break,
            }
        }
    });
    println!("Welcome to RustyHeadphones! For help on how to use it use the help command or reference the README :)");
    let config = Config::builder()
        .history_ignore_space(true)
        .completion_type(CompletionType::List)
        .build();
    
    let h = helpers::HeadphoneHelper::new(main_path);
    let mut rl = Editor::with_config(config)?;
    rl.set_helper(Some(h));
    loop {
        let p = String::from(">>");
        let readline = rl.readline(&p);
        match readline {
            Ok(line) => {
                rl.add_history_entry(line.as_str())?;
                let Some(cmd) = parse_command(&line) else {
                    continue;
                };
                let tx = tx.clone();
                let cmd_copy = cmd.clone();
                if let Err(e) = tx.try_send(cmd_copy){
                    println!("Failed to send command: {}", e);
                }
                if let AudioCommand::Exit = cmd{
                    break
                }
            }
            Err(ReadlineError::Interrupted) => {
                continue;
            }
            Err(ReadlineError::Eof) => {
                if let Err(e) = tx.send(AudioCommand::Exit).await {
                    println!("Failed to send command: {}", e);
                }
                break;
            }
            Err(err) => {
                println!("Error: {err:?}");
                if let Err(e) = tx.send(AudioCommand::Exit).await {
                    println!("Failed to send command: {}", e);
                }
                break;
            }
        }
    }
    if let Err(e) = audio_handle.await {
        println!("Audio thread error: {}", e);
    }
    if let Err(e) = printer_task.await{
        println!("Printer thread error: {}", e);
    }
    println!("Goodbye! :)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_preserves_path_case_and_spaces() {
        assert!(matches!(
            parse_command("PLAY C:\\Music\\MiXeD Track.MP3"),
            Some(AudioCommand::Play(Some(path)))
                if path == "C:\\Music\\MiXeD Track.MP3"
        ));
    }

    #[test]
    fn command_name_is_case_insensitive() {
        assert!(matches!(
            parse_command("VoLuMe SET 50"),
            Some(AudioCommand::VolumeChanger(options))
                if options == vec!["set", "50"]
        ));
    }
}
