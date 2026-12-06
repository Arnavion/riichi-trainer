use std::io::BufRead as _;

fn main() {
	let mut args = std::env::args();
	let arg0 = args.next().unwrap();

	if main_inner(&mut std::io::stdout().lock(), &arg0, args).is_err() {
		print_help(&mut std::io::stderr().lock(), &arg0);
		std::process::exit(1);
	}
}

fn main_inner(stdout: &mut impl std::io::Write, arg0: &str, mut args: impl Iterator<Item = String>) -> Result<(), ()> {
	let valid_fu_enabled: std::collections::BTreeSet<u8> = (20..=110).step_by(10).chain(std::iter::once(25)).collect();
	let mut fu_enabled = Default::default();

	let valid_han_enabled: std::collections::BTreeSet<u8> = (1..=4).collect();
	let mut han_enabled = Default::default();

	let mut oya_enabled = false;
	let mut ko_enabled = false;

	let mut tsumo_enabled = false;
	let mut ron_enabled = false;

	let mut mangan_threshold = 2000;

	while let Some(arg) = args.next() {
		match &*arg {
			"--help" => {
				print_help(stdout, arg0);
				std::process::exit(0);
			},

			"--fu" =>
				match parse_fu_enabled(args.next(), &mut fu_enabled) {
					Ok(()) => (),
					Err(None) => {
						eprintln!("no value specified for --fu");
						return Err(());
					},
					Err(Some(arg)) => {
						eprintln!("malformed fu value {arg:?} specified for --fu");
						return Err(());
					},
				},

			"--han" =>
				match parse_han_enabled(args.next(), &mut han_enabled) {
					Ok(()) => (),
					Err(None) => {
						eprintln!("no value specified for --han");
						return Err(());
					},
					Err(Some(arg)) => {
						eprintln!("malformed han value {arg:?} specified for --han");
						return Err(());
					},
				},

			"--kiriage" => mangan_threshold = 1920,

			"--oya" => oya_enabled = true,

			"--ko" => ko_enabled = true,

			"--tsumo" => tsumo_enabled = true,

			"--ron" => ron_enabled = true,

			_ => {
				eprintln!("unexpected arg {arg:?}");
				return Err(());
			},
		}
	}

	if fu_enabled.is_empty() {
		fu_enabled = valid_fu_enabled;
	}
	else {
		fu_enabled = &fu_enabled & &valid_fu_enabled;
	}
	let fu_enabled: Vec<_> = fu_enabled.into_iter().collect();

	if han_enabled.is_empty() {
		han_enabled = valid_han_enabled;
	}
	else {
		han_enabled = &han_enabled & &valid_han_enabled;
	}
	let han_enabled: Vec<_> = han_enabled.into_iter().collect();

	let player_roles_enabled: &[_] = match (oya_enabled, ko_enabled) {
		(true, true) | (false, false) => &[PlayerRole::Oya, PlayerRole::Ko],
		(true, false) => &[PlayerRole::Oya],
		(false, true) => &[PlayerRole::Ko],
	};

	let agaris_enabled: &[_] = match (tsumo_enabled, ron_enabled) {
		(true, true) | (false, false) => &[Agari::Tsumo, Agari::Ron],
		(true, false) => &[Agari::Tsumo],
		(false, true) => &[Agari::Ron],
	};

	let mut rng = rand::rng();

	let mut stdin = std::io::stdin().lock();
	let mut input = String::new();

	let mut num_correct = 0;
	let mut num_incorrect = 0;
	let mut correct_streak = 0;

	let mut questions: Vec<_> =
		fu_enabled.iter()
		.flat_map(|&fu| han_enabled.iter().map(move |&han| (fu, han)))
		.filter_map(|(fu, han)| {
			let fu = u32::from(fu);
			let han = u32::from(han);

			if fu < 30 && han == 1 { return None; }

			let basic_points = (fu << 2) << han;
			if basic_points >= mangan_threshold { return None; }

			Some((fu, han, basic_points))
		})
		.flat_map(|(fu, han, basic_points)| agaris_enabled.iter().map(move |agari| (fu, han, basic_points, agari)))
		.filter(|&(fu, han, _basic_points, agari)| !(fu == 25 && han == 2 && matches!(agari, Agari::Tsumo)))
		.flat_map(|(fu, han, basic_points, agari)| player_roles_enabled.iter().map(move |player_role| (fu, han, basic_points, player_role, agari)))
		.collect();

	loop {
		rand::seq::SliceRandom::shuffle(&mut *questions, &mut rng);
		let mut perfect_run = true;

		for (i, (fu, han, basic_points, player_role, agari)) in questions.iter().enumerate() {
			let (expected_points1, expected_points2, correct_str) = match (player_role, agari) {
				(PlayerRole::Oya, Agari::Tsumo) => {
					let points = (basic_points * 2).next_multiple_of(100);
					(points, None, format!("{points} all"))
				},
				(PlayerRole::Oya, Agari::Ron) => {
					let points = (basic_points * 6).next_multiple_of(100);
					(points, None, points.to_string())
				},
				(PlayerRole::Ko, Agari::Tsumo) => {
					let ko_points = basic_points.next_multiple_of(100);
					let oya_points = (basic_points * 2).next_multiple_of(100);
					(ko_points, Some(oya_points), format!("{ko_points}, {oya_points}"))
				},
				(PlayerRole::Ko, Agari::Ron) => {
					let points = (basic_points * 4).next_multiple_of(100);
					(points, None, points.to_string())
				},
			};

			let Ok(()) = writeln!(stdout, "# {} / {} : {player_role} no {han} han {fu} fu {agari}-agari", i + 1, questions.len()) else { return Ok(()); };
			let Ok(()) = write!(stdout, "? ") else { return Ok(()); };
			if matches!(agari, Agari::Tsumo) {
				let Ok(()) = (match player_role {
					PlayerRole::Oya => write!(stdout, "(all) "),
					PlayerRole::Ko => write!(stdout, "(/) "),
				}) else { return Ok(()); };
			}
			let Ok(()) = stdout.flush() else { return Ok(()); };

			let Ok(read) = stdin.read_line(&mut input) else { return Ok(()); };
			if read == 0 { return Ok(()); }

			let answered_correctly = 'answer: {
				let points = input[..read].trim();
				if let Some(expected_points2) = expected_points2 {
					let mut parts =
						if points.contains(',') {
							points.split(',')
						}
						else {
							points.split(' ')
						};
					let Some(ko) = parts.next() else {
						let Ok(()) = writeln!(stdout, "Malformed input. Answer was {expected_points1},{expected_points2}") else { return Ok(()); };
						break 'answer false;
					};
					let Ok(ko) = ko.parse::<u32>() else {
						let Ok(()) = writeln!(stdout, "Malformed input. Answer was {expected_points1},{expected_points2}") else { return Ok(()); };
						break 'answer false;
					};
					let Some(oya) = parts.next() else {
						let Ok(()) = writeln!(stdout, "Malformed input. Answer was {expected_points1},{expected_points2}") else { return Ok(()); };
						break 'answer false;
					};
					let oya = oya.trim_start();
					let Ok(oya) = oya.parse::<u32>() else {
						let Ok(()) = writeln!(stdout, "Malformed input. Answer was {expected_points1},{expected_points2}") else { return Ok(()); };
						break 'answer false;
					};
					if parts.next().is_some() {
						let Ok(()) = writeln!(stdout, "Malformed input. Answer was {expected_points1},{expected_points2}") else { return Ok(()); };
						break 'answer false;
					}
					if
						(ko != expected_points1 && ko * 100 != expected_points1) ||
						(oya != expected_points2 && oya * 100 != expected_points2)
					{
						let Ok(()) = writeln!(stdout, "Wrong. Answer was {expected_points1},{expected_points2}") else { return Ok(()); };
						break 'answer false;
					}
				}
				else {
					let Ok(points) = points.parse::<u32>() else {
						let Ok(()) = writeln!(stdout, "Malformed input. Answer was {expected_points1}") else { return Ok(()); };
						break 'answer false;
					};
					if points != expected_points1 && points * 100 != expected_points1 {
						let Ok(()) = writeln!(stdout, "Wrong. Answer was {expected_points1}") else { return Ok(()); };
						break 'answer false;
					}
				}

				let Ok(()) = writeln!(stdout, "Correct! {correct_str}") else { return Ok(()); };
				true
			};

			input.clear();

			if answered_correctly {
				num_correct += 1;
				correct_streak += 1;
			}
			else {
				num_incorrect += 1;
				correct_streak = 0;
				perfect_run = false;
			}

			let Ok(()) = write!(stdout, "{num_correct} correct, {num_incorrect} incorrect") else { return Ok(()); };
			if correct_streak > 1 {
				let Ok(()) = write!(stdout, ", {correct_streak} streak") else { return Ok(()); };
			}
			let Ok(()) = writeln!(stdout) else { return Ok(()); };

			let Ok(()) = writeln!(stdout) else { return Ok(()); };
		}

		if perfect_run {
			let Ok(()) = writeln!(stdout, "You win!") else { return Ok(()); };
			break;
		}
	}

	Ok(())
}

fn print_help(w: &mut impl std::io::Write, arg0: &str) {
	_ = write!(w, "\
Points trainer. Asks questions for how many points an oya / ko scores with tsumo- / ron-agari for a given han and fu.

Usage: {arg0} [--help] [--fu <FU>] [--han <HAN>] [--kiriage] [--oya] [--ko] [--tsumo] [--ron]

FU and HAN can be specified as a single number `20`, or a hyphen-separated (inclusive) range of numbers `40-70`, or a comma-separated list of numbers or ranges `20,40-70`.

If --fu is not specified, all valid fu between 20 and 110 are enabled.

If --han is not specified, all han between 1 and 4 are enabled.

If --kiriage is specified, 4 han 30 fu and 3 han 60 fu will not be asked.

If --oya is specified, questions about oya will be asked. If --ko is specified, questions about ko will be asked. If neither is specified or both are specified, questions about both will be asked.

If --tsumo is specified, questions about tsumo will be asked. If --ron is specified, questions about ron will be asked. If neither is specified or both are specified, questions about both will be asked.

The program generates all possible questions for the given parameters, shuffles them and asks them. If a full set is answered correctly, you win and the program exits. If any question is answered incorrectly, that set is marked failed, and once all remaining questions in it have been asked, a new set of newly shuffled questions starts.

Answers can be specified in full, or with the trailing two zeros omitted. Eg the answer for ko ron 1 han 30 fu can be specified as either `10` or `1000`.

Ko tsumo questions expect the answer to be two numbers separated by a space or comma, the ko number first and the oya number second. Eg the answer for ko tsumo 1 han 30 fu can be specified as `3 5` or `300 500` or `3,5` or `300,500`.


Examples:

    # Ask all questions
    $ {arg0}

    # Only ask questions about fu between 30 and 40
    $ {arg0} --fu 30-40
");
}

fn parse_fu_enabled(arg: Option<String>, result: &mut std::collections::BTreeSet<u8>) -> Result<(), Option<String>> {
	let Some(arg) = arg else {
		return Err(None);
	};
	for fu in arg.split(',') {
		if let Ok(fu) = fu.parse::<u8>() {
			result.insert(fu);
		}
		else {
			let mut parts = fu.split('-');
			let Some(lo) = parts.next() else { return Err(Some(arg)); };
			let Ok(lo) = lo.parse::<u8>() else { return Err(Some(arg)); };
			let Some(hi) = parts.next() else { return Err(Some(arg)); };
			let Ok(hi) = hi.parse::<u8>() else { return Err(Some(arg)); };
			if parts.next().is_some() {
				return Err(Some(arg));
			}
			for fu in lo..=hi {
				if fu == 25 || fu % 10 == 0 {
					result.insert(fu);
				}
			}
		}
	}
	Ok(())
}

fn parse_han_enabled(arg: Option<String>, result: &mut std::collections::BTreeSet<u8>) -> Result<(), Option<String>> {
	let Some(arg) = arg else {
		return Err(None);
	};
	for han in arg.split(',') {
		if let Ok(han) = han.parse::<u8>() {
			result.insert(han);
		}
		else {
			let mut parts = han.split('-');
			let Some(lo) = parts.next() else { return Err(Some(arg)); };
			let Ok(lo) = lo.parse::<u8>() else { return Err(Some(arg)); };
			let Some(hi) = parts.next() else { return Err(Some(arg)); };
			let Ok(hi) = hi.parse::<u8>() else { return Err(Some(arg)); };
			if parts.next().is_some() {
				return Err(Some(arg));
			}
			for han in lo..=hi {
				result.insert(han);
			}
		}
	}
	Ok(())
}

#[derive(Clone, Copy, Debug)]
enum PlayerRole {
	Oya,
	Ko,
}

impl std::fmt::Display for PlayerRole {
	fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::Oya => f.write_str("oya"),
			Self::Ko => f.write_str("ko"),
		}
	}
}

#[derive(Clone, Copy, Debug)]
enum Agari {
	Tsumo,
	Ron,
}

impl std::fmt::Display for Agari {
	fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::Tsumo => f.write_str("tsumo"),
			Self::Ron => f.write_str("ron"),
		}
	}
}
