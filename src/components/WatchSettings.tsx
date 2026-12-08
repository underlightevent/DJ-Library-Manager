import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ClipboardCopy, ExternalLink, Link2, Plus, Star, Unlink } from "lucide-react";
import { isCoreError } from "../core/api";
import { DiscogsSettings } from "./DiscogsSettings";
import { DEFAULT_LABELS, OPEN_PLATFORMS, readList, spotifyConnect, spotifyDisconnect, spotifyStatus, tidalConnect, tidalDisconnect, tidalPlaylists, tidalStatus, watchOpenUrl, accountConnect, accountDisconnect, accountPlaylists, accountSetSecret, accountStatus, openAccountImport, type AccountService, type AccountStatus, type SpotifyStatus, type TidalPlaylist } from "../core/watch";

interface Props {
  values: Record<string, string>;
  onSettingChange: (key: string, value: string) => void;
  onToast: (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
}

const SOURCES = ["apple", "deezer", "musicbrainz"] as const;

/** Réglages › Veille musicale : sources gratuites et compte Spotify lié (phase 5). */
export function WatchSettings({ values, onSettingChange, onToast }: Props) {
  const { t } = useTranslation();
  const [status, setStatus] = useState<SpotifyStatus | null>(null);
  const [clientId, setClientId] = useState("");
  const [connecting, setConnecting] = useState(false);

  useEffect(() => {
    void spotifyStatus()
      .then((s) => {
        setStatus(s);
        setClientId(s.clientId);
      })
      .catch(() => {});
  }, []);

  const errorText = (e: unknown) =>
    isCoreError(e) ? t(`watch.errors.${e.code}`, { defaultValue: e.detail }) : t("errors.internal");

  const saveClientId = (v: string) => {
    setClientId(v);
    onSettingChange("spotify_client_id", v.trim());
  };

  const connect = async () => {
    setConnecting(true);
    try {
      const user = await spotifyConnect();
      setStatus((s) => (s ? { ...s, user } : s));
      onToast(t("watch.spotify.linked", { user }));
    } catch (e) {
      onToast(errorText(e), undefined, "error");
    } finally {
      setConnecting(false);
    }
  };

  const disconnect = async () => {
    try {
      await spotifyDisconnect();
      setStatus((s) => (s ? { ...s, user: "" } : s));
      onToast(t("watch.spotify.unlinked"));
    } catch (e) {
      onToast(errorText(e), undefined, "error");
    }
  };

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      onToast(t("watch.spotify.copied"));
    } catch {
      onToast(text);
    }
  };

  const redirect = status?.redirect ?? "http://127.0.0.1:43821/callback";

  // Labels : liste par défaut + labels ajoutés ; favoris (étoile).
  const favs = readList(values.watch_labels_fav);
  const custom = readList(values.watch_labels_custom);
  const [newLabel, setNewLabel] = useState("");
  const allLabels = [...new Set([...DEFAULT_LABELS, ...custom])].sort((a, b) => a.localeCompare(b, undefined, { sensitivity: "base" }));
  const toggleFav = (l: string) => {
    const on = favs.some((x) => x.toLowerCase() === l.toLowerCase());
    onSettingChange("watch_labels_fav", JSON.stringify(on ? favs.filter((x) => x.toLowerCase() !== l.toLowerCase()) : [...favs, l]));
  };
  const addCustom = () => {
    const l = newLabel.trim();
    if (!l) return;
    const exists = allLabels.find((x) => x.toLowerCase() === l.toLowerCase());
    if (!exists) onSettingChange("watch_labels_custom", JSON.stringify([...custom, l]));
    // Un label ajouté devient favori (c'est la raison habituelle de l'ajouter).
    if (!favs.some((x) => x.toLowerCase() === l.toLowerCase())) onSettingChange("watch_labels_fav", JSON.stringify([...favs, exists ?? l]));
    setNewLabel("");
  };
  const removeCustom = (l: string) => {
    onSettingChange("watch_labels_custom", JSON.stringify(custom.filter((x) => x !== l)));
    onSettingChange("watch_labels_fav", JSON.stringify(favs.filter((x) => x !== l)));
  };

  return (
    <section>
      <h2>{t("watch.settings.title")}</h2>
      <p className="hint">{t("watch.settings.hint")}</p>
      <div className="checks">
        {SOURCES.map((s) => (
          <label key={s}>
            <input type="checkbox" checked={values[`watch_${s}`] === "true"} onChange={(e) => onSettingChange(`watch_${s}`, String(e.target.checked))} />
            <span>
              <strong>{t(`watch.sources.${s}`)}</strong> — {t(`watch.settings.${s}`)}
            </span>
          </label>
        ))}
      </div>
      <DiscogsSettings onToast={onToast} />

      <h3 className="form-label">{t("watch.settings.previewTitle")}</h3>
      <p className="hint">{t("watch.settings.previewHint")}</p>
      <label className="chip-select">
        {t("watch.settings.previewLabel")}
        <select value={values.watch_preview || "deezer"} onChange={(e) => onSettingChange("watch_preview", e.target.value)}>
          <option value="deezer">Deezer</option>
          <option value="apple">Apple Music</option>
          <option value="off">{t("watch.settings.previewOff")}</option>
        </select>
      </label>

      <h3 className="form-label">{t("watch.settings.openTitle")}</h3>
      <p className="hint">{t("watch.settings.openHint")}</p>
      <label className="chip-select">
        {t("watch.settings.openLabel")}
        <select value={values.watch_open_with || "source"} onChange={(e) => onSettingChange("watch_open_with", e.target.value)}>
          {OPEN_PLATFORMS.map((p) => (
            <option key={p} value={p}>{t(`watch.sites.${p}`)}</option>
          ))}
        </select>
      </label>

      <h3 className="form-label">{t("watch.labels.title")}</h3>
      <p className="hint">{t("watch.labels.hint")}</p>
      <div className="label-list" role="group" aria-label={t("watch.labels.title")}>
        {allLabels.map((l) => {
          const fav = favs.some((x) => x.toLowerCase() === l.toLowerCase());
          const mine = custom.includes(l);
          return (
            <span key={l} className={`label-chip${fav ? " fav" : ""}`}>
              <button className="label-star" aria-pressed={fav} title={fav ? t("watch.labels.unfav") : t("watch.labels.fav")} onClick={() => toggleFav(l)}>
                <Star size={13} fill={fav ? "currentColor" : "none"} aria-hidden /> {l}
              </button>
              {mine && (
                <button className="label-remove" aria-label={t("watch.labels.remove", { label: l })} title={t("watch.labels.remove", { label: l })} onClick={() => removeCustom(l)}>
                  ×
                </button>
              )}
            </span>
          );
        })}
      </div>
      <form
        className="folder-actions"
        onSubmit={(e) => {
          e.preventDefault();
          addCustom();
        }}
      >
        <input className="text-input" value={newLabel} placeholder={t("watch.labels.addPlaceholder")} aria-label={t("watch.labels.addPlaceholder")} onChange={(e) => setNewLabel(e.target.value)} />
        <button className="btn btn-small" type="submit" disabled={!newLabel.trim()}>
          <Plus size={14} aria-hidden /> {t("watch.labels.add")}
        </button>
      </form>

      <h3 className="form-label">{t("watch.settings.spotify")}</h3>
      <p className="hint">{t("watch.settings.spotifyHint")}</p>
      {status?.user ? (
        <div className="folder-actions">
          <span>{t("watch.settings.linkedAs", { user: status.user })}</span>
          <button className="btn btn-small" onClick={() => void disconnect()}>
            <Unlink size={14} aria-hidden /> {t("watch.settings.disconnect")}
          </button>
        </div>
      ) : (
        <>
          <ol className="steps small">
            <li>
              {t("watch.settings.step1")}{" "}
              <button className="link-btn" onClick={() => void watchOpenUrl("https://developer.spotify.com/dashboard")}>
                developer.spotify.com <ExternalLink size={12} aria-hidden />
              </button>
            </li>
            <li>
              {t("watch.settings.step2")} <code>{redirect}</code>{" "}
              <button className="icon-btn" aria-label={t("watch.spotify.copy")} title={t("watch.spotify.copy")} onClick={() => void copy(redirect)}>
                <ClipboardCopy size={14} aria-hidden />
              </button>
            </li>
            <li>{t("watch.settings.step3")}</li>
            <li>{t("watch.settings.step4")}</li>
          </ol>
          <div className="folder-actions">
            <input
              className="text-input"
              value={clientId}
              placeholder={t("watch.settings.clientId")}
              aria-label={t("watch.settings.clientId")}
              spellCheck={false}
              onChange={(e) => saveClientId(e.target.value)}
            />
            <button className="btn btn-primary btn-small" disabled={!clientId.trim() || connecting} onClick={() => void connect()}>
              <Link2 size={14} aria-hidden /> {connecting ? t("watch.settings.connecting") : t("watch.settings.connect")}
            </button>
          </div>
          {connecting && <p className="muted small">{t("watch.settings.connectingHint")}</p>}
        </>
      )}
      <TidalAccount onSettingChange={onSettingChange} onToast={onToast} copy={copy} errorText={errorText} />
      <DevAccount service="soundcloud" dashboard="https://soundcloud.com/you/apps" onSettingChange={onSettingChange} onToast={onToast} copy={copy} errorText={errorText} />
      <DevAccount service="youtube" dashboard="https://console.cloud.google.com/apis/credentials" onSettingChange={onSettingChange} onToast={onToast} copy={copy} errorText={errorText} />
      <p className="muted small">{t("watch.settings.others")}</p>
    </section>
  );
}

/** Compte Tidal lié (0.9.37) : identifiant client de l'application créée sur developer.tidal.com,
 * connexion dans le navigateur (le mot de passe n'est jamais tapé dans l'application). */
function TidalAccount({ onSettingChange, onToast, copy, errorText }: {
  onSettingChange: Props["onSettingChange"];
  onToast: Props["onToast"];
  copy: (text: string) => Promise<void>;
  errorText: (e: unknown) => string;
}) {
  const { t } = useTranslation();
  const [status, setStatus] = useState<SpotifyStatus | null>(null);
  const [clientId, setClientId] = useState("");
  const [connecting, setConnecting] = useState(false);
  const [lists, setLists] = useState<TidalPlaylist[] | null>(null);
  useEffect(() => {
    void tidalStatus()
      .then((st) => {
        setStatus(st);
        setClientId(st.clientId);
      })
      .catch(() => {});
  }, []);
  const redirect = status?.redirect ?? "http://127.0.0.1:43821/callback";
  const connect = async () => {
    setConnecting(true);
    try {
      const user = await tidalConnect();
      setStatus((x) => (x ? { ...x, user } : x));
      onToast(t("watch.tidal.linked", { user }));
    } catch (e) {
      onToast(errorText(e), undefined, "error");
    } finally {
      setConnecting(false);
    }
  };
  const disconnect = async () => {
    try {
      await tidalDisconnect();
      setStatus((x) => (x ? { ...x, user: "" } : x));
      setLists(null);
      onToast(t("watch.tidal.unlinked"));
    } catch (e) {
      onToast(errorText(e), undefined, "error");
    }
  };
  const showLists = async () => {
    try {
      setLists(await tidalPlaylists());
    } catch (e) {
      onToast(errorText(e), undefined, "error");
    }
  };
  return (
    <>
      <h3 className="form-label">{t("watch.tidal.title")}</h3>
      <p className="hint">{t("watch.tidal.hint")}</p>
      {status?.user ? (
        <>
          <div className="folder-actions">
            <span>{t("watch.accounts.linkedAs", { service: "Tidal", user: status.user })}</span>
            <button className="btn btn-small" onClick={() => void showLists()}>{t("watch.tidal.playlists")}</button>
            <button className="btn btn-small" onClick={() => void disconnect()}>
              <Unlink size={14} aria-hidden /> {t("watch.settings.disconnect")}
            </button>
          </div>
          {lists && (lists.length ? (
            <ul className="small">
              {lists.map((p) => <li key={p.id}>{p.name} <span className="muted">· {t("playlists.count", { count: p.count })}</span> <button className="link-btn small" onClick={() => openAccountImport("tidal", p.id)}>{t("plImport.importThis")}</button></li>)}
            </ul>
          ) : <p className="muted small">{t("watch.tidal.noPlaylists")}</p>)}
        </>
      ) : (
        <>
          <ol className="steps small">
            <li>
              {t("watch.tidal.step1")}{" "}
              <button className="link-btn" onClick={() => void watchOpenUrl("https://developer.tidal.com/dashboard")}>
                developer.tidal.com <ExternalLink size={12} aria-hidden />
              </button>
            </li>
            <li>
              {t("watch.settings.step2")} <code>{redirect}</code>{" "}
              <button className="icon-btn" aria-label={t("watch.spotify.copy")} title={t("watch.spotify.copy")} onClick={() => void copy(redirect)}>
                <ClipboardCopy size={14} aria-hidden />
              </button>
            </li>
            <li>{t("watch.tidal.step3")}</li>
            <li>{t("watch.tidal.step4")}</li>
          </ol>
          <div className="folder-actions">
            <input
              className="text-input"
              value={clientId}
              placeholder={t("watch.tidal.clientId")}
              aria-label={t("watch.tidal.clientId")}
              spellCheck={false}
              onChange={(e) => {
                setClientId(e.target.value);
                onSettingChange("tidal_client_id", e.target.value.trim());
              }}
            />
            <button className="btn btn-primary btn-small" disabled={!clientId.trim() || connecting} onClick={() => void connect()}>
              <Link2 size={14} aria-hidden /> {connecting ? t("watch.settings.connecting") : t("watch.tidal.connect")}
            </button>
          </div>
          {connecting && <p className="muted small">{t("watch.tidal.connectingHint")}</p>}
        </>
      )}
    </>
  );
}

/** Compte SoundCloud ou YouTube lié (0.9.38, D-921) : identifiant client (réglage) et secret
 * client (trousseau du système) de l'application créée par l'utilisateur chez le service. */
function DevAccount({ service, dashboard, onSettingChange, onToast, copy, errorText }: {
  service: AccountService;
  dashboard: string;
  onSettingChange: Props["onSettingChange"];
  onToast: Props["onToast"];
  copy: (text: string) => Promise<void>;
  errorText: (e: unknown) => string;
}) {
  const { t } = useTranslation();
  const k = (key: string, o?: Record<string, unknown>) => t(`watch.accounts.${service}.${key}`, o ?? {});
  const g = (key: string, o?: Record<string, unknown>) => t(`watch.accounts.${key}`, o ?? {});
  const [status, setStatus] = useState<AccountStatus | null>(null);
  const [clientId, setClientId] = useState("");
  const [secret, setSecret] = useState("");
  const [connecting, setConnecting] = useState(false);
  const [lists, setLists] = useState<TidalPlaylist[] | null>(null);
  useEffect(() => {
    void accountStatus(service)
      .then((st) => {
        setStatus(st);
        setClientId(st.clientId);
      })
      .catch(() => {});
  }, [service]);
  const redirect = status?.redirect ?? "http://127.0.0.1:43821/callback";
  const saveSecret = async () => {
    try {
      await accountSetSecret(service, secret.trim());
      setStatus((x) => (x ? { ...x, hasSecret: secret.trim() !== "" } : x));
      setSecret("");
      onToast(g("secretSaved"));
    } catch (e) {
      onToast(errorText(e), undefined, "error");
    }
  };
  const connect = async () => {
    setConnecting(true);
    try {
      const user = await accountConnect(service);
      setStatus((x) => (x ? { ...x, user } : x));
      onToast(g("linked", { service: k("name"), user }));
    } catch (e) {
      onToast(errorText(e), undefined, "error");
    } finally {
      setConnecting(false);
    }
  };
  const disconnect = async () => {
    try {
      await accountDisconnect(service);
      setStatus((x) => (x ? { ...x, user: "" } : x));
      setLists(null);
      onToast(g("unlinked", { service: k("name") }));
    } catch (e) {
      onToast(errorText(e), undefined, "error");
    }
  };
  const showLists = async () => {
    try {
      setLists(await accountPlaylists(service));
    } catch (e) {
      onToast(errorText(e), undefined, "error");
    }
  };
  const needSecret = service === "soundcloud" && !status?.hasSecret;
  return (
    <>
      <h3 className="form-label">{k("title")}</h3>
      <p className="hint">{k("hint")}</p>
      {status?.user ? (
        <>
          <div className="folder-actions">
            <span>{g("linkedAs", { service: k("name"), user: status.user })}</span>
            <button className="btn btn-small" onClick={() => void showLists()}>{g("playlists")}</button>
            <button className="btn btn-small" onClick={() => void disconnect()}>
              <Unlink size={14} aria-hidden /> {t("watch.settings.disconnect")}
            </button>
          </div>
          {lists && (lists.length ? (
            <ul className="small">
              {lists.map((p) => <li key={p.id}>{p.name} <span className="muted">· {t("playlists.count", { count: p.count })}</span> <button className="link-btn small" onClick={() => openAccountImport(service, p.id)}>{t("plImport.importThis")}</button></li>)}
            </ul>
          ) : <p className="muted small">{g("noPlaylists")}</p>)}
        </>
      ) : (
        <>
          <ol className="steps small">
            <li>
              {k("step1")}{" "}
              <button className="link-btn" onClick={() => void watchOpenUrl(dashboard)}>
                {new URL(dashboard).host} <ExternalLink size={12} aria-hidden />
              </button>
            </li>
            <li>
              {k("step2")} <code>{redirect}</code>{" "}
              <button className="icon-btn" aria-label={t("watch.spotify.copy")} title={t("watch.spotify.copy")} onClick={() => void copy(redirect)}>
                <ClipboardCopy size={14} aria-hidden />
              </button>
            </li>
            <li>{k("step3")}</li>
          </ol>
          <div className="folder-actions">
            <input
              className="text-input"
              value={clientId}
              placeholder={g("clientId", { service: k("name") })}
              aria-label={g("clientId", { service: k("name") })}
              spellCheck={false}
              onChange={(e) => {
                setClientId(e.target.value);
                onSettingChange(`${service}_client_id`, e.target.value.trim());
              }}
            />
          </div>
          <div className="folder-actions">
            <input
              className="text-input"
              type="password"
              value={secret}
              autoComplete="off"
              placeholder={status?.hasSecret ? g("secretKept") : service === "soundcloud" ? g("secretRequired") : g("secretOptional")}
              aria-label={g("secret", { service: k("name") })}
              spellCheck={false}
              onChange={(e) => setSecret(e.target.value)}
            />
            <button className="btn btn-small" disabled={!secret.trim()} onClick={() => void saveSecret()}>{g("saveSecret")}</button>
          </div>
          <div className="folder-actions">
            <button className="btn btn-primary btn-small" disabled={!clientId.trim() || needSecret || connecting} onClick={() => void connect()}>
              <Link2 size={14} aria-hidden /> {connecting ? t("watch.settings.connecting") : g("connect", { service: k("name") })}
            </button>
          </div>
          {connecting && <p className="muted small">{g("connectingHint", { service: k("name") })}</p>}
        </>
      )}
    </>
  );
}
