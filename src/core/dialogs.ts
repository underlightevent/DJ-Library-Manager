/** Questions posées à l'utilisateur dans une fenêtre de l'application (0.9.46).
 * `window.confirm` et `window.prompt` ne conviennent pas : dans l'application installée, la
 * question n'était jamais affichée et la réponse toujours « oui » (DECISIONS D-954). */

export interface AskRequest {
  kind: "confirm" | "prompt";
  title: string;
  text?: string;
  /** Texte proposé (saisie d'un nom). */
  initial?: string;
  okLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
  resolve: (v: string | null) => void;
}

type Listener = (r: AskRequest) => void;
let listener: Listener | null = null;

/** Branché par `DialogHost` : sans fenêtre pour poser la question, la réponse est « non ». */
export function setAskListener(l: Listener | null): void {
  listener = l;
}

export interface ConfirmOptions {
  title: string;
  text?: string;
  okLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
}

/** Vrai seulement si l'utilisateur a cliqué sur le bouton d'accord. */
export function askConfirm(o: ConfirmOptions): Promise<boolean> {
  return new Promise((done) => {
    if (!listener) return done(false);
    listener({ ...o, kind: "confirm", resolve: (v) => done(v !== null) });
  });
}

/** Texte saisi, sans espaces autour ; null si l'utilisateur a renoncé ou n'a rien tapé. */
export function askText(o: { title: string; text?: string; initial?: string; okLabel?: string }): Promise<string | null> {
  return new Promise((done) => {
    if (!listener) return done(null);
    listener({ ...o, kind: "prompt", resolve: (v) => done(v?.trim() || null) });
  });
}
