use tm_replay::*;

const USAGE: &'static str = "Usage: tm_replay [OPTIONS] --slp-file <SLP_FILE> --start-frame <START_FRAME> --num-frames <NUM_FRAMES>

Options:
  -s, --slp-file <SLP_FILE>        Path to the input Slippi replay file
  -f, --start-frame <START_FRAME>  Start frame for the recording
  -n, --num-frames <NUM_FRAMES>    Number of frames to record [default: 360]
  -o, --output-file <OUTPUT_FILE>  Output filepath for the savestate [default: new_recording.gci]
  -m, --name <NAME>                Name to give to the recording (max 31 ASCII characters) [default: new_recording]
  -p, --human-port <low|high>      Which player you play in Training Mode [default: low]
  -c, --cpu-slot-slp <SLP_FILE>    Another replay of the same position: its CPU inputs fill the
                                   next CPU recording slot (up to 5), and the CPU plays a random
                                   slot each time the savestate loads
  -l, --line-slp <SLP_FILE>        Another run of the same position played by both sides: its
                                   human inputs fill HMN slot 2 and its CPU inputs the next CPU
                                   slot; prints \"line cpu slot: N\"
  -y, --play                       You play as soon as it opens: the CPU plays its recording and the
                                   savestate loads again when that ends (HMN Mode Off, Auto
                                   Restore On); without it both sides play back
  -h, --help                       Print help

Prints \"export frame: N\" (the replay frame the savestate is on) once it is made.
";

fn parse_str(args: &[String], i: &mut usize) -> Result<String, String> {
    match args.get(*i+1) {
        Some(s) => {
            *i += 2;
            Ok(s.clone())
        }
        None => Err(format!("Error: flag '{}' requires an argument", args[*i]).into())
    }
}

fn parse_num(args: &[String], i: &mut usize) -> Result<usize, String> {
    match args.get(*i+1) {
        Some(s) => {
            match s.parse::<usize>() {
                Ok(n) => {
                    *i += 2;
                    Ok(n)
                }
                Err(_) => {
                    Err(format!("Error: '{}' is not a number", args[*i+1]).into())
                }
            }
        }
        None => Err(format!("Error: flag '{}' requires an argument", args[*i]).into())
    }
}

fn main() {
    match run() {
        Ok(_) => {},
        Err(e) => {
            eprint!("{}\n\n{}", e, USAGE);
            std::process::exit(1);
        }
    }
}

fn run() -> Result<(), String> {
    let args = std::env::args().collect::<Vec<_>>();

    if args.len() == 1 {
        print!("{}", USAGE);
        return Ok(());
    }

    let mut file = None;
    let mut start_frame = None;
    let mut num_frames = 360;
    let mut output_file = String::from("new_recording.gci");
    let mut name = String::from("new_recording");
    let mut flags = 0;
    let mut human = HumanPort::HumanLowPort;
    let mut cpu_slot_files: Vec<String> = Vec::new();
    let mut line_file: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-s" | "--slp-file" => file = Some(parse_str(&args, &mut i)?),
            "-c" | "--cpu-slot-slp" => cpu_slot_files.push(parse_str(&args, &mut i)?),
            "-l" | "--line-slp" => line_file = Some(parse_str(&args, &mut i)?),
            "-f" | "--start-frame" => start_frame = Some(parse_num(&args, &mut i)?),
            "-n" | "--num-frames" => num_frames = parse_num(&args, &mut i)?,
            "-o" | "--output-file" => output_file = parse_str(&args, &mut i)?,
            "-m" | "--name" => name = parse_str(&args, &mut i)?,
            "-sw" | "--swap-sheik-zelda" => {
                flags |= tm_replay::replay_flags::SWAP_SHEIK_ZELDA;
                i += 1;
            }
            "-y" | "--play" => {
                flags |= tm_replay::replay_flags::PLAY;
                i += 1;
            }
            "-p" | "--human-port" => {
                human = match parse_str(&args, &mut i)?.as_str() {
                    "low" => HumanPort::HumanLowPort,
                    "high" => HumanPort::HumanHighPort,
                    other => return Err(format!("Error: --human-port is low or high, not '{}'", other)),
                };
            }
            "-h" | "--help" => {
                print!("{}", USAGE);
                return Ok(());
            }
            err => return Err(format!("Error: Unknown argument '{}'", err).into())
        }
    }
    
    let file = match file {
        Some(s) => s,
        None => return Err("Error: '--slp-file' argument is required".into()),
    };

    let start_frame = match start_frame {
        Some(s) => s,
        None => return Err("Error: '--start-frame' argument is required".into()),
    };

    let game = match slp_parser::read_game(std::path::Path::new(&file)) {
        Ok(game) => game,
        Err(e) => return Err(format!("Error: failed to parse slp file: {}", e).into()),
    };

    if cpu_slot_files.len() > 5 {
        return Err("Error: at most 5 --cpu-slot-slp files (6 CPU slots)".into());
    }
    let mut extra = Vec::with_capacity(cpu_slot_files.len());
    for f in &cpu_slot_files {
        match slp_parser::read_game(std::path::Path::new(f)) {
            Ok(g) => extra.push(g),
            Err(e) => return Err(format!("Error: failed to parse slp file '{}': {}", f, e)),
        }
    }

    let line = match &line_file {
        Some(f) => match slp_parser::read_game(std::path::Path::new(f)) {
            Ok(g) => Some(g),
            Err(e) => return Err(format!("Error: failed to parse slp file '{}': {}", f, e)),
        },
        None => None,
    };

    match construct_tm_replay_from_slp_lines(&game, &extra, line.as_ref(), human, start_frame,
                                             num_frames, &name, flags) {
        Ok(out) => {
            std::fs::write(&output_file, &out.savestate)
                .map_err(|e| format!("Could not write output file '{}': {}", &output_file, e))?;
            println!("Savestate file '{}' created", &output_file);
            println!("export frame: {}", out.export_frame);
            if let Some(s) = out.line_cpu_slot {
                println!("line cpu slot: {}", s);
            }
            Ok(())
        }
        Err(e) => match e {
            ReplayCreationError::NotTwoPlayerGame => {
                return Err("Exports are only allowed in 1v1 replays.".into());
            }
            ReplayCreationError::RecordingOutOfBounds => {
                return Err("The specified frame range is out of bounds".into());
            }
            ReplayCreationError::DurationTooLong => {
                return Err(
                    "Error: The duration exceeds the maximum allowed length (3600 frames)".into(),
                );
            }
            ReplayCreationError::NoGoodExportFrame => {
                return Err(
                    "Error: Could not find a good export frame.".into(),
                );
            }
            ReplayCreationError::FilenameTooLong => {
                return Err(
                    "Error: The provided name is too long (max 31 ASCII characters)".into(),
                );
            }
            ReplayCreationError::FilenameNotASCII => {
                return Err("Error: The provided name contains non-ASCII characters".into());
            }
            ReplayCreationError::SpecialActionState => {
                return Err(
                    "Error: The character is in a special action state, which is not supported"
                        .into(),
                );
            }
            ReplayCreationError::ZeldaOnCpu => {
                return Err("Error: Zelda as CPU is not supported due to a known bug".into());
            }
            ReplayCreationError::OutdatedReplay => {
                return Err(format!(
                    "Error: Replay is out of date. Minimum slp version is {}.{}.0",
                    MIN_VERSION_MAJOR, MIN_VERSION_MINOR
                ));
            }
        },
    }
}
