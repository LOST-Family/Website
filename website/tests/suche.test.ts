// Großzügige Suche (Lauf ui-gefuehl, 21.12.2026). Aufruf: node --test tests/
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { passtZurSuche, normTag, discordIdAus } from '../src/lib/suche.ts';

test('Tag mit oder ohne #, mit Leerzeichen, klein, O statt 0', () => {
    for (const q of ['#2820UPPQC', '2820UPPQC', ' 2820 uppqc ', '#282OUPPQC', '2820u']) {
        assert.ok(passtZurSuche('Irgendwer', '#2820UPPQC', q), q);
    }
    assert.ok(!passtZurSuche('Irgendwer', '#2820UPPQC', '#9999'));
});

test('Name: Groß/klein und doppelte Leerzeichen egal', () => {
    assert.ok(passtZurSuche('Anna  Maria', '#P', 'anna maria'));
    assert.ok(passtZurSuche('ÄRGER', '#P', 'ärg'));
    assert.ok(passtZurSuche('x', '#P', '   '));
    assert.ok(!passtZurSuche('Bert', '#P', 'anna'));
});

test('Satzzeichen im Namen finden nicht zufällig Tags', () => {
    // „#“ allein ergibt leeren Tag – darf nicht alles treffen außer über den Namen
    assert.equal(normTag('#'), '');
    assert.ok(!passtZurSuche('Bert', '#ABC', '#'));
});

test('Discord-ID aus Erwähnung oder mit Leerzeichen', () => {
    assert.equal(discordIdAus('<@326398089298444290>'), '326398089298444290');
    assert.equal(discordIdAus('<@!326398089298444290>'), '326398089298444290');
    assert.equal(discordIdAus(' 3263 9808 9298 4442 90 '), '326398089298444290');
    assert.equal(discordIdAus('abc'), 'abc');
});
