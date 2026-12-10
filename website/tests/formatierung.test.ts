// Discord-Text → HTML für {@html}. Was hier hineinkommt, schreibt jeder, der ein
// Ticket öffnet, oder ein fremder Bot (Embeds). Gelesen wird es von Team und
// Admins. Geprüft wird nicht nur an Beispielen, sondern an einer Invariante:
// im Ergebnis gibt es nur die erlaubten Tags, `<a>` nur mit http(s)-Adresse und
// genau den erwarteten Attributen — auch für zufällig zusammengewürfelte Eingaben.
// Aufruf: node --test tests/   (im Ordner website)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { esc, formatiere, discordText } from '../src/lib/formatierung.ts';

const ERLAUBT = new Set(['strong', 'em', 'u', 's', 'code', 'pre', 'a']);

/** Jedes `<` im Ergebnis muss ein erlaubtes Tag öffnen oder schließen. */
function nurErlaubtesHtml(html: string, quelle: string): void {
    const tagMuster = /<(\/?)([a-z]+)([^>]*)>/g;
    let rest = html;
    for (const m of html.matchAll(tagMuster)) {
        const [ganz, zu, name, attrs] = m;
        assert.ok(ERLAUBT.has(name), `Tag <${name}> aus ${JSON.stringify(quelle)}: ${html}`);
        if (name === 'a' && !zu) {
            const a = attrs.match(/^ href="([^"]*)" target="_blank" rel="noreferrer"$/);
            assert.ok(a, `Link-Attribute ${JSON.stringify(attrs)} aus ${JSON.stringify(quelle)}`);
            assert.match(a![1], /^https?:\/\//i, `href aus ${JSON.stringify(quelle)}`);
        } else {
            assert.equal(attrs, '', `Attribute an <${name}> aus ${JSON.stringify(quelle)}: ${html}`);
        }
        rest = rest.replace(ganz, '');
    }
    assert.ok(!rest.includes('<'), `rohes < übrig aus ${JSON.stringify(quelle)}: ${html}`);
    assert.ok(!rest.includes('>'), `rohes > übrig aus ${JSON.stringify(quelle)}: ${html}`);
    assert.ok(!/javascript:/i.test(html.match(/href="[^"]*"/g)?.join('') ?? ''), html);
}

const BOESE = [
    '<script>alert(1)</script>',
    '<img src=x onerror=alert(1)>',
    '"><svg onload=alert(1)>',
    'javascript:alert(1)',
    '[klick](javascript:alert(1))',
    'https://x.de/"onmouseover="alert(1)',
    'https://x.de/<script>',
    '<https://x.de/?a=1&b=2>',
    '`<b>`',
    '```html\n<script>x</script>\n```',
    '**<i>fett</i>**',
    '*__~~`a`~~__*',
    'https://a.de/`code`',
    '`https://a.de/"x`',
    '\u00000\u0000',
    '`x` \u00000\u0000 https://a.de',
    'https://a\u00000\u0000',
    '&lt;script&gt; schon maskiert',
    '**https://a.de/**"**',
    'https://a.de/&quot;onclick=alert(1)',
];

test('böse Eingaben ergeben nur erlaubtes HTML', () => {
    for (const b of BOESE) {
        nurErlaubtesHtml(formatiere(b), b);
        nurErlaubtesHtml(discordText(b), b);
    }
});

test('Beispiele werden richtig ausgezeichnet', () => {
    assert.equal(formatiere('**fett** und *kursiv*'), '<strong>fett</strong> und <em>kursiv</em>');
    assert.equal(formatiere('__u__ ~~s~~ `c`'), '<u>u</u> <s>s</s> <code>c</code>');
    assert.equal(formatiere('```js\n<b>\n```'), '<pre>&lt;b&gt;</pre>');
    assert.equal(
        formatiere('siehe https://lost-family.de/a?b=1&c=2.'),
        'siehe <a href="https://lost-family.de/a?b=1&amp;c=2" target="_blank" rel="noreferrer">https://lost-family.de/a?b=1&amp;c=2</a>.',
    );
    // Spitze Klammern um die Adresse gehören nicht in den Link
    assert.match(formatiere('<https://x.de>'), /href="https:\/\/x\.de"/);
    // Markdown in Adressen bleibt Adresse
    assert.match(formatiere('https://x.de/a*b*c'), /href="https:\/\/x\.de\/a\*b\*c"/);
    // Leeres
    assert.equal(formatiere(null), '');
    assert.equal(formatiere(''), '');
    assert.equal(esc(`<"&'>`), `&lt;&quot;&amp;'&gt;`);
});

test('Zufallseingaben aus gefährlichen Zeichen ergeben nur erlaubtes HTML', () => {
    const bausteine = ['<', '>', '"', "'", '&', '*', '**', '_', '__', '~~', '`', '```', '\n', ' ', 'a', '1',
        'https://', 'http://x.y/', 'javascript:', 'onerror=', '<img ', '<a href=', '\u0000', '0', '&amp;', '&quot;', '.', ')'];
    let s = 12345;
    const zufall = (n: number) => ((s = (s * 1103515245 + 12345) & 0x7fffffff), s % n);
    for (let i = 0; i < 5000; i++) {
        let e = '';
        const laenge = 1 + zufall(14);
        for (let j = 0; j < laenge; j++) e += bausteine[zufall(bausteine.length)];
        nurErlaubtesHtml(formatiere(e), e);
        nurErlaubtesHtml(discordText(e), e);
    }
});
