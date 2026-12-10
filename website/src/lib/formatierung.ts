/**
 * Discord-Text als HTML für `{@html …}`. Ticketnachrichten schreibt jeder, der
 * ein Ticket öffnet, Embeds kommen von fremden Bots — alles hier ist fremder
 * Text und landet bei Team und Admins im Browser. Deshalb: **erst alles
 * maskieren, dann gezielt Auszeichnung einsetzen.** Aus den Svelte-Dateien
 * hierher gezogen, damit es getestet werden kann (`tests/formatierung.test.ts`).
 */

export function esc(t: string): string {
    return t
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;');
}

/** Inline-Auszeichnung (Fett, Kursiv, Unterstrichen, Durchgestrichen, Code, Links). Zuerst wird alles maskiert. */
export function inline(roh: string): string {
    const teile: string[] = [];
    const merke = (html: string) => `\u0000${teile.push(html) - 1}\u0000`;
    let t = esc(roh);
    t = t.replace(/`([^`\n]+)`/g, (_, c) => merke(`<code>${c}</code>`));
    // Der Text ist hier schon maskiert: ein `&` beginnt immer eine Entität.
    // Nur `&amp;` (ein echtes &) gehört zur Adresse; an `&lt;`, `&gt;`,
    // `&quot;` endet sie – sonst wandert bei `<https://…>` oder
    // "https://…" ein halbes `&gt`/`&quot` in den Link.
    t = t.replace(/https?:\/\/(?:&amp;|[^\s<&])*(?:&amp;|[^\s<&.,;:!?)\]*~])/g, (u) =>
        merke(`<a href="${u}" target="_blank" rel="noreferrer">${u}</a>`),
    );
    t = t
        .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
        .replace(/__(.+?)__/g, '<u>$1</u>')
        .replace(/~~(.+?)~~/g, '<s>$1</s>')
        .replace(/\*(?!\s)(.+?)\*/g, '<em>$1</em>');
    return t.replace(/\u0000(\d+)\u0000/g, (_, n) => teile[Number(n)]);
}

/** Discord-Text als sicheres HTML: Codeblöcke, dann Inline-Auszeichnung. */
export function formatiere(text: string | null | undefined): string {
    if (!text) return '';
    let aus = '';
    let pos = 0;
    for (const m of text.matchAll(/```(?:[\w+-]+\n)?([\s\S]*?)```/g)) {
        aus += inline(text.slice(pos, m.index));
        aus += `<pre>${esc(m[1].replace(/\n$/, ''))}</pre>`;
        pos = (m.index ?? 0) + m[0].length;
    }
    return aus + inline(text.slice(pos));
}

/**
 * Sehr kleiner Teil von Discords Markdown für die Vorschau. Erst alles
 * maskieren, dann gezielt Fett/Kursiv/Unterstrichen einsetzen — so kann
 * kein eingegebenes HTML durchrutschen.
 */
export function discordText(text: string): string {
    return text
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
        .replace(/__(.+?)__/g, '<u>$1</u>')
        .replace(/\*(.+?)\*/g, '<em>$1</em>');
}
