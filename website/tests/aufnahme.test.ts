// Aufnahmebedingungen: echte Datei, kaputte Datei, fehlende Datei – nie der Spielwert.
import assert from 'node:assert/strict';
import { afterEach, test } from 'node:test';
import { AUFNAHME_DATEI, ladeAufnahme, leseAufnahme } from '../src/lib/heim/aufnahme.ts';
import { bedingung, ladeClans } from '../src/lib/heim/daten.ts';

const echt = globalThis.fetch;
afterEach(() => {
    globalThis.fetch = echt;
});

test('liest nur kurze, harmlose Sätze', () => {
    const gut = { '#2YVPC20UY': 'ab Rathaus 17', '#2YUPV0UYC': 'ab Rathaus 19 & Legend 1/2', '#2LG222Q0L': 'ab Rathaus 14, komplett F2P' };
    assert.deepEqual(leseAufnahme({ clans: { ...gut, '#AAA': '<b>x</b>', '#BBB': 'x'.repeat(41), '#CCC': 17, kein: 'ab Rathaus 1' } }), gut);
    for (const kaputt of [null, undefined, [], 'x', {}, { clans: null }, { clans: 'x' }]) assert.deepEqual(leseAufnahme(kaputt), {});
});

test('fehlende Datei: leer statt Fehler', async () => {
    globalThis.fetch = async () => new Response('<!doctype html>', { status: 200 });
    assert.deepEqual(await ladeAufnahme(), {});
    globalThis.fetch = async () => new Response('', { status: 404 });
    assert.deepEqual(await ladeAufnahme(), {});
    globalThis.fetch = async () => {
        throw new TypeError('Netz weg');
    };
    assert.deepEqual(await ladeAufnahme(), {});
});

test('Startseite: Bedingung aus der Datei, der Spielwert taucht nie auf', async () => {
    const antwort = (datei: unknown) => async (url: any) => {
        const u = String(url);
        if (u === AUFNAHME_DATEI) return datei ? Response.json(datei) : new Response('', { status: 404 });
        if (u.endsWith('/api/coc/clans')) return Response.json([{ tag: '#2YVPC20UY', nameDB: 'LOST 6', index: 1 }]);
        if (u.includes('/api/coc/clans/')) return Response.json({ requiredTownhallLevel: 13, requiredTrophies: 0 });
        return Response.json([]);
    };
    globalThis.fetch = antwort({ clans: { '#2YVPC20UY': 'ab Rathaus 17' } }) as typeof fetch;
    assert.equal(bedingung((await ladeClans(''))[0].clans[0]), 'ab Rathaus 17');
    globalThis.fetch = antwort(null) as typeof fetch;
    assert.equal(bedingung((await ladeClans(''))[0].clans[0]), null);
});
