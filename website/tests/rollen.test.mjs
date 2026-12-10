// Rollen im Frontend: muss zu get_role_priority im Backend passen (sonst zeigt
// die Seite Knöpfe, die das Backend abweist, oder versteckt erlaubte), und die
// „Ansicht als“-Umschaltung darf nur echten Admins etwas ändern.
// auth.ts liest import.meta.env, deshalb über Vite geladen statt direkt.
// Aufruf: node --test tests/   (im Ordner website)
import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { get } from 'svelte/store';
import { createServer } from 'vite';

let vite, auth, rollen;
before(async () => {
    vite = await createServer({
        configFile: false,
        root: new URL('..', import.meta.url).pathname,
        logLevel: 'silent',
        server: { middlewareMode: true, hmr: false, ws: false },
        appType: 'custom',
    });
    auth = await vite.ssrLoadModule('/src/lib/auth.ts');
    rollen = await vite.ssrLoadModule('/src/lib/roleUtils.ts');
});
after(() => vite?.close());

/** Die Rangtabelle aus backend/src/auth.rs, wie sie dort im match steht. */
function backendTabelle() {
    const rs = readFileSync(new URL('../../backend/src/auth.rs', import.meta.url), 'utf8');
    const fn = rs.slice(rs.indexOf('pub fn get_role_priority'));
    const koerper = fn.slice(0, fn.indexOf('\n}\n'));
    const tabelle = new Map();
    for (const [, namen, wert] of koerper.matchAll(/((?:"[A-Z]+"\s*\|?\s*)+)=>\s*(\d+)/g)) {
        for (const [, n] of namen.matchAll(/"([A-Z]+)"/g)) tabelle.set(n, Number(wert));
    }
    assert.ok(tabelle.size >= 10, `Backend-Tabelle nicht gefunden (${tabelle.size})`);
    return tabelle;
}

test('Frontend-Ränge = Backend-Ränge', () => {
    for (const [name, wert] of backendTabelle()) {
        for (const schreibweise of [name, name.toLowerCase()]) {
            assert.equal(auth.getRolePriority(schreibweise), wert, `${schreibweise}`);
        }
    }
    for (const unbekannt of ['', 'VIZE', 'ADMINISTRATOR', 'hiddencoleader', null, undefined]) {
        assert.equal(auth.getRolePriority(unbekannt), 0, String(unbekannt));
    }
});

test('hasRequiredRole: Schwellen wie im Backend', () => {
    const t = backendTabelle();
    for (const [a, wa] of t) for (const [b, wb] of t) {
        assert.equal(auth.hasRequiredRole(a, b), wa >= wb, `${a} ≥ ${b}`);
    }
    assert.equal(auth.hasRequiredRole(null, 'MEMBER'), false);
    assert.equal(auth.hasRequiredRole(null, 'NOTINCLAN'), true);
});

const nutzer = (extra) => ({
    discord_id: '1', username: 'u', global_name: null, nickname: null, avatar: null,
    highest_role: 'MEMBER', is_admin: false,
    linked_players: ['#A'], linked_cr_players: ['#C'], linked_bs_players: ['#B'], ...extra,
});

test('„Ansicht als“ wirkt nur für echte Admins und behält die Konten', async () => {
    // fetchUser über einen nachgestellten /auth/me
    const echtesFetch = globalThis.fetch;
    let antwort = nutzer();
    globalThis.fetch = async () => ({ ok: true, json: async () => antwort });
    try {
        await auth.fetchUser();
        auth.userOverride.set({ is_admin: true, highest_role: 'LEADER' });
        assert.equal(get(auth.user).is_admin, false, 'Nicht-Admin darf sich nicht hochstufen');
        assert.equal(get(auth.user).highest_role, 'MEMBER');

        antwort = nutzer({ is_admin: true, highest_role: 'ADMIN' });
        await auth.fetchUser();
        auth.userOverride.set({ is_admin: false, highest_role: 'ELDER' });
        const u = get(auth.user);
        assert.equal(u.is_admin, false);
        assert.equal(u.highest_role, 'ELDER');
        assert.deepEqual(u.linked_players, ['#A']);
        assert.equal(get(auth.realUser).is_admin, true, 'der echte Stand bleibt sichtbar');
        auth.userOverride.set({ highest_role: null });
        assert.equal(get(auth.user).highest_role, null, 'null heißt „ohne Rang“');
        assert.equal(get(auth.user).is_admin, true, 'nicht überschrieben bleibt echt');

        // /auth/me antwortet nicht ok → abgemeldet
        globalThis.fetch = async () => ({ ok: false, json: async () => ({}) });
        await auth.fetchUser();
        assert.equal(get(auth.user), null);
        assert.equal(get(auth.loading), false);
        // Netz weg → ebenfalls abgemeldet, kein Wurf
        globalThis.fetch = async () => { throw new Error('weg'); };
        const fehler = console.error; console.error = () => {};
        try { await auth.fetchUser(); } finally { console.error = fehler; }
        assert.equal(get(auth.user), null);
    } finally {
        globalThis.fetch = echtesFetch;
        auth.userOverride.set(null);
    }
});

test('Rangnamen je Spiel', () => {
    const { getRoleDisplay, isRoleWrong } = rollen;
    assert.equal(getRoleDisplay('admin', 'coc'), 'Ältester');
    assert.equal(getRoleDisplay('admin', 'cr'), 'Mitglied');
    assert.equal(getRoleDisplay('admin', 'bs'), 'Mitglied');
    assert.equal(getRoleDisplay('vicePresident', 'bs'), 'Vize-Anführer');
    assert.equal(getRoleDisplay('COPRESIDENT', 'bs'), 'Vize-Anführer');
    assert.equal(getRoleDisplay('senior', 'bs'), 'Ältester');
    assert.equal(getRoleDisplay('hiddencoleader'), 'Vize (versteckt)');
    assert.equal(getRoleDisplay(undefined), '');
    // Spielrolle (API) gegen Sollrolle (Bot)
    assert.equal(isRoleWrong('admin', 'ELDER', true), false, 'CoC: admin = Ältester');
    assert.equal(isRoleWrong('admin', 'ELDER', false), true, 'CR: admin ist kein Ältester');
    assert.equal(isRoleWrong('vicePresident', 'COPRESIDENT', false), false);
    assert.equal(isRoleWrong('senior', 'SENIOR', false), false);
    assert.equal(isRoleWrong('member', 'COLEADER'), true);
    assert.equal(isRoleWrong('member', null), false, 'ohne Sollrolle nie falsch');
});

test('Spielername: Tag ist kein Name', () => {
    const { getPlayerName } = rollen;
    assert.equal(getPlayerName({ name: 'Hans' }), 'Hans');
    assert.equal(getPlayerName({ name: '#ABC', nickname: 'Nick' }), 'Nick');
    assert.equal(getPlayerName({ name: '#ABC' }), '#ABC');
    assert.equal(getPlayerName({}), 'Unbekannt');
});
