/**
 * Ce que dit l'indicateur « Travail en cours » pour chaque appel au moteur (0.9.43).
 *
 * - `null` : appel d'arrière-plan ou qui a déjà son propre signe d'attente à l'écran (pochettes,
 *   recherche en ligne au fil de la frappe…). L'indicateur général ne s'affiche pas pour lui.
 * - sinon : clé de traduction sous « busy.what », pour que l'on sache toujours sur quoi
 *   l'application travaille.
 */
const QUIET = new Set([
  "log_message",
  "track_cover",
  "waveform",
  "djedit_waveform",
  "studio_waveform",
  "online_cover_previews",
  "universal_online",
  "update_check",
  "drag_out",
  "drag_over_other",
  "cloud_sync",
  "cloud_free",
  "tasks_list",
  "task_cancel",
  "similar_tracks",
  "similar_play",
]);

/** Premier motif qui convient : du plus précis au plus général. */
const LABELS: [RegExp, string][] = [
  [/^(account|spotify|tidal)_connect$/, "connect"],
  [/^(spotify_|tidal_|account_|streaming_|youtube_)/, "account"],
  [/^(import_|playlist_import)/, "importPlaylist"],
  [/^(online_|cover_from_url|discogs_)/, "online"],
  [/^(watch_|wishlist_)/, "watch"],
  [/^lyrics_/, "lyrics"],
  [/^(library_|get_settings|startup_|folders_list|playlists_list|tags_list|stats_|health_|missing_list|inbox_list|set_tracks)/, "library"],
  [/^(tracks_edit|tracks_sync|tracks_set|track_set|title_format|clean_|dates_|parse_|latin_|analysis_apply|tag_)/, "tags"],
  [/^history_/, "history"],
  [/^(tracks_move|folder_|rename_|inbox_file|relocate_)/, "files"],
  [/^duplicates_/, "duplicates"],
  [/^quarantine_/, "quarantine"],
  [/^(convert_|cover_prepare|image_data)/, "convert"],
  [/^(rekordbox_|export_)/, "export"],
  [/^(backup_|usb_|database_)/, "copy"],
  [/^remaster_/, "remaster"],
  [/^silence_/, "silence"],
  [/^djedit_/, "djedit"],
  [/^(studio_|transition_|mix_)/, "studio"],
  [/^(quality_|structure_|analysis_|loudness_|vocals_|stems_)/, "analysis"],
  [/^(set_|setlist_)/, "sets"],
  [/^(player_|continuous_|open_file)/, "player"],
  [/^update_install$/, "update"],
];

export function isQuiet(cmd: string): boolean {
  return QUIET.has(cmd);
}

/** Clé de l'opération, ou `null` si elle n'est pas nommée (texte général). */
export function busyKey(cmd: string): string | null {
  // « set_setting » est un réglage, pas un set de morceaux.
  if (cmd === "set_setting") return null;
  return LABELS.find(([re]) => re.test(cmd))?.[1] ?? null;
}
