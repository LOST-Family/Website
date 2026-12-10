// node --test tests/mitgliederzahl.test.ts  (Node ≥ 23 entfernt die Typen selbst)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { zahlImSpiel, zahlAusBotliste } from '../src/lib/mitgliederzahl.ts';

test('Spielzahl aus der Clanliste', () => {
    assert.equal(zahlImSpiel({ tag: '#2QC0QQPQ2', mitgliederImSpiel: 43 }), 43);
    assert.equal(zahlImSpiel({ tag: '#X', mitgliederImSpiel: 0 }), 0);
    assert.equal(zahlImSpiel({ tag: '#X' }), null);
    assert.equal(zahlImSpiel({ mitgliederImSpiel: '43' }), null);
    assert.equal(zahlImSpiel(null), null);
});

test('Rückfall Bot-Liste zählt keine versteckten und keine NOTINCLAN', () => {
    const liste = [
        { tag: '#A', roleInClan: 'MEMBER' },
        { tag: '#B', roleInClan: 'COLEADER', isHidden: true },
        { tag: '#C', roleInClan: 'NOTINCLAN' },
        { tag: '#D', roleInClan: 'notInClan' },
        { roleInClan: 'MEMBER' },
        null,
    ];
    assert.equal(zahlAusBotliste(liste), 1);
    assert.equal(zahlAusBotliste({ error: 'x' }), null);
});
