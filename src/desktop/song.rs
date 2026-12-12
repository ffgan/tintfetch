pub(crate) fn song(format: &str, player: &str) -> String {
    if !crate::util::command_exists("playerctl") {
        return String::new();
    }
    let mut template = "{{artist}} - {{title}}";
    if format.contains("%album%") && format.contains("%artist%") && format.contains("%title%") {
        template = "{{artist}} - {{album}} - {{title}}";
    } else if format.contains("%title%") && !format.contains("%artist%") {
        template = "{{title}}";
    }
    let player = player.trim();
    let out = if !player.is_empty() && player != "auto" && player != "playerctl" {
        crate::util::run_command(
            "playerctl",
            &["-p", player, "metadata", "--format", template],
        )
    } else {
        crate::util::run_command("playerctl", &["metadata", "--format", template])
    };
    if out.contains("No players found") || out.contains("No player could handle this command") {
        return String::new();
    }
    out.trim().to_string()
}
