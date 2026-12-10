<script lang="ts">
    // Startseite: holt die Clans aller drei Spiele samt Mitgliederzahlen einmal
    // und reicht sie an Held und Clanliste weiter.
    import { onMount } from 'svelte';
    import type { GameType } from './auth';
    import { getApiPrefix } from './auth';
    import Hero from './Hero.svelte';
    import DiscordSection from './DiscordSection.svelte';
    import ClansSection from './ClansSection.svelte';
    import FeaturesSection from './FeaturesSection.svelte';
    import { zahlImSpiel, zahlAusBotliste } from './mitgliederzahl';

    export let apiBaseUrl: string;
    export let fallbackIcon: string;
    export let theme: 'dark' | 'light' = 'dark';
    export let mounted = false;
    export let kothImage = '';
    export let pushEventImage = '';
    export let bigFarmImage = '';
    export let twoVtwoImage = '';

    const vorlage: { typ: GameType; name: string; einheit: string; kapazitaet: number }[] = [
        { typ: 'coc', name: 'Clash of Clans', einheit: 'Clans', kapazitaet: 50 },
        { typ: 'cr', name: 'Clash Royale', einheit: 'Clans', kapazitaet: 50 },
        { typ: 'bs', name: 'Brawl Stars', einheit: 'Clubs', kapazitaet: 30 },
    ];

    let spiele = vorlage.map((v) => ({
        ...v,
        clans: [] as any[],
        zahlen: {} as Record<string, number | null>,
    }));
    let laedt = true;
    let fehler = false;

    async function ladeSpiel(i: number) {
        const prefix = getApiPrefix(spiele[i].typ);
        const res = await fetch(`${apiBaseUrl}${prefix}/clans`);
        if (!res.ok) throw new Error(`HTTP ${res.status}`);
        const daten = await res.json();
        const clans = (Array.isArray(daten) ? daten : []).sort(
            (a: any, b: any) => (a.index || 0) - (b.index || 0),
        );
        spiele[i].clans = clans;
        spiele = spiele;
        // Zahl aus dem Spiel (Backend hängt sie an die Liste); nur wo sie fehlt,
        // auf die Bot-Liste zurückfallen.
        for (const c of clans) spiele[i].zahlen[c.tag] = zahlImSpiel(c);
        spiele = spiele;
        await Promise.all(
            clans
                .filter((c: any) => spiele[i].zahlen[c.tag] === null)
                .map(async (c: any) => {
                    try {
                        const r = await fetch(
                            `${apiBaseUrl}${prefix}/clans/${encodeURIComponent(c.tag)}/members-lite`,
                        );
                        if (!r.ok) throw new Error('x');
                        spiele[i].zahlen[c.tag] = zahlAusBotliste(await r.json());
                    } catch {
                        spiele[i].zahlen[c.tag] = null;
                    }
                    spiele = spiele;
                }),
        );
    }

    onMount(async () => {
        const erg = await Promise.allSettled(spiele.map((_, i) => ladeSpiel(i)));
        fehler = erg.every((e) => e.status === 'rejected');
        laedt = false;
    });

    $: clanAnzahl = laedt ? null : spiele.reduce((s, x) => s + x.clans.length, 0) || null;
    $: mitglieder = spiele.reduce(
        (s, x) => s + Object.values(x.zahlen).reduce<number>((a, n) => a + (n ?? 0), 0),
        0,
    );
    $: mitgliederFertig = !laedt && mitglieder > 0 ? mitglieder : null;
</script>

<Hero {clanAnzahl} mitglieder={mitgliederFertig} {theme} {mounted} />
<ClansSection {theme} {spiele} {laedt} {fehler} on:navigate />
<DiscordSection {theme} {fallbackIcon} />
<FeaturesSection {theme} {kothImage} {pushEventImage} {bigFarmImage} {twoVtwoImage} />
