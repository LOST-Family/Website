<script lang="ts">
    // Startseite „Vereinsheim“ (21.12.2026, Jonas: „mach deine Empfehlung wie du denkst. beeindruck mich“).
    // Aufbau: Name + Satz aus echten Zahlen + was heute los ist, darunter die Clans als Wimpelketten
    // (CoC, dann CR und BS), die CWL-Ehrentafel, und am Brett der Aushang (Events) neben der
    // LostSMP-Bestenliste. Alle Daten aus den bestehenden Quellen (heim/daten.ts), nichts erfunden.
    // Die Minecraft-Adresse steht bewusst nicht hier (Regelwerk: nur im Discord).
    import { onMount, onDestroy, createEventDispatcher } from 'svelte';
    import './heim/heim.css';
    import Wimpelkette from './heim/Wimpelkette.svelte';
    import CwlTafel from './heim/CwlTafel.svelte';
    import Aushang from './heim/Aushang.svelte';
    import type { SpielDaten, DiscordDaten, Rangliste } from './heim/daten';
    import {
        SPIELE,
        EINLADUNG,
        ladeClans,
        ladeDiscord,
        ladeBestenliste,
        kalender,
        heute as heuteBerechnen,
        tageszeile,
        datumLang,
        spielZeile,
        zahl,
    } from './heim/daten';

    export let apiBaseUrl: string;

    const dispatch = createEventDispatcher<{ navigate: string }>();
    const weiter = (e: CustomEvent<string>) => dispatch('navigate', e.detail);

    const HEUTE = heuteBerechnen();
    const TERMINE = kalender(HEUTE);
    const CWL = TERMINE.find((t) => t.id === 'cwl') ?? null;
    const HEUTE_SATZ = tageszeile(HEUTE);
    // Heute gezählte Clans je Spiel – nur für die Platzhalter, damit beim Laden nichts nachrutscht
    const ERWARTET: Record<string, number> = { coc: 9, cr: 3, bs: 4 };

    let spiele: SpielDaten[] = SPIELE.map((s) => ({ ...s, clans: [], fehler: false }));
    let laedt = true;
    let dc: DiscordDaten | null = null;
    let bestenliste: Rangliste[] | null = null;
    let bestenlisteLaedt = true;
    let weht = false;

    $: clanZahl = laedt ? null : spiele.reduce((n, s) => n + s.clans.length, 0) || null;
    $: coc = spiele.find((s) => s.typ === 'coc');
    $: cr = spiele.find((s) => s.typ === 'cr');
    $: bs = spiele.find((s) => s.typ === 'bs');
    $: einladung = dc?.einladung ?? EINLADUNG;
    $: zahlenDa = !laedt && dc !== null;

    // ---- Kopf/Fuß in Holz, solange die Startseite steht
    let themeAlt: string | null = null;
    // Beim Umschalten Blau ↔ Holz keine Übergänge (sonst blendet der Kopf über und der Knopf blitzt kurz cyan)
    function ohneUebergang(f: () => void) {
        const h = document.documentElement;
        h.classList.add('ohne-uebergang');
        f();
        void h.offsetHeight;
        requestAnimationFrame(() => requestAnimationFrame(() => h.classList.remove('ohne-uebergang')));
    }
    function heimAn() {
        ohneUebergang(() => document.documentElement.classList.add('heim'));
        const m = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
        if (m) {
            themeAlt = m.content;
            m.content = '#1c1712';
        }
    }
    function heimAus() {
        ohneUebergang(() => document.documentElement.classList.remove('heim'));
        const m = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
        if (m && themeAlt) m.content = themeAlt;
    }

    // ---- Mitlaufender Bewerben-Knopf am Handy, sobald der obere aus dem Bild ist
    let bewerbenKnopf: HTMLAnchorElement;
    let leisteAn = false;
    let beobachter: IntersectionObserver | null = null;

    onMount(() => {
        heimAn();
        const ruhig = matchMedia('(prefers-reduced-motion: reduce)').matches;
        let schonGeweht = false;
        try {
            schonGeweht = sessionStorage.getItem('heim-weht') === '1';
        } catch {
            /* ohne Speicher eben jedes Mal ruhig */
            schonGeweht = true;
        }

        ladeClans(apiBaseUrl).then((s) => {
            spiele = s;
            laedt = false;
            if (!ruhig && !schonGeweht) {
                weht = true;
                try {
                    sessionStorage.setItem('heim-weht', '1');
                } catch {
                    /* egal */
                }
            }
        });
        ladeDiscord(apiBaseUrl).then((d) => (dc = d));
        ladeBestenliste().then((b) => {
            bestenliste = b;
            bestenlisteLaedt = false;
        });

        if ('IntersectionObserver' in window && bewerbenKnopf) {
            beobachter = new IntersectionObserver(([e]) => {
                leisteAn = !e.isIntersecting && e.boundingClientRect.top < 0;
            });
            beobachter.observe(bewerbenKnopf);
        }
    });
    onDestroy(() => {
        beobachter?.disconnect();
        if (typeof document !== 'undefined') heimAus();
    });
</script>

<div class="heim-seite">
    <section class="vorn" aria-labelledby="heim-titel">
        <div class="vorn-text">
            <h1 id="heim-titel" class="gross">LOST Family</h1>
            <div class="vorn-rechts">
                <!-- Zahlen haben beim Laden Platzhalter derselben Breite (tabellarische Ziffern), damit kein Wort springt -->
                <p class="satz">
                    <b class="z" class:laedt={!zahlenDa}>{zahlenDa ? zahl(clanZahl) : '00'}&nbsp;Clans</b> in Clash of Clans,
                    Clash Royale und Brawl Stars, dazu ein eigener Minecraft-Server. Im Discord treffen sich
                    <b class="z" class:laedt={!zahlenDa}>{zahlenDa ? zahl(dc?.mitglieder) : '0.000'}</b>&nbsp;Leute{#if !zahlenDa || dc?.online}, <b class="z" class:laedt={!zahlenDa}>{zahlenDa ? zahl(dc?.online) : '000'}</b>&nbsp;sind gerade da{/if}.
                    Wer mitspielen will, bewirbt sich dort.
                </p>
                <p class="heute"><b>{datumLang(HEUTE)}.</b> {HEUTE_SATZ}</p>
                <a class="knopf" href={einladung} bind:this={bewerbenKnopf}>Im Discord bewerben</a>
            </div>
        </div>
        <Wimpelkette
            typ="coc"
            titel="Clash of Clans"
            einheit="Clans"
            zeile={coc && !laedt && coc.clans.length ? spielZeile(coc) : ''}
            clans={coc?.clans ?? []}
            {laedt}
            fehler={coc?.fehler ?? false}
            erwartet={ERWARTET.coc}
            {weht}
            on:navigate={weiter}
        />
    </section>

    <section class="wand2" aria-label="Clash Royale und Brawl Stars">
        <Wimpelkette
            typ="cr"
            titel="Clash Royale"
            einheit="Clans"
            zeile={cr && !laedt && cr.clans.length ? spielZeile(cr) : ''}
            clans={cr?.clans ?? []}
            {laedt}
            fehler={cr?.fehler ?? false}
            erwartet={ERWARTET.cr}
            {weht}
            on:navigate={weiter}
        />
        <Wimpelkette
            typ="bs"
            titel="Brawl Stars"
            einheit="Clubs"
            zeile={bs && !laedt && bs.clans.length ? spielZeile(bs) : ''}
            clans={bs?.clans ?? []}
            {laedt}
            fehler={bs?.fehler ?? false}
            erwartet={ERWARTET.bs}
            {weht}
            on:navigate={weiter}
        />
    </section>

    <CwlTafel clans={coc?.clans ?? []} {laedt} fehler={coc?.fehler ?? false} cwl={CWL} heute={HEUTE} on:navigate={weiter} />

    <div class="brett">
        <Aushang termine={TERMINE} heute={HEUTE} />

        <section class="smp" aria-labelledby="smp-titel">
            <h2 id="smp-titel" class="gross">LostSMP</h2>
            <p class="smp-text">
                Unser Survival-Server, kostenlos für die Community. Mit Discord anmelden, Minecraft-Namen
                eintragen, dann stehst du auf der Whitelist. Die Serveradresse steht im Discord.
            </p>
            {#if bestenlisteLaedt}
                <div class="besten" aria-busy="true">
                    {#each Array(3) as _}
                        <div class="bl-liste skel" aria-hidden="true">
                            <span class="sk-t"></span>
                            {#each Array(3) as __}<span class="sk-z"></span>{/each}
                        </div>
                    {/each}
                    <span class="nur-vorleser" role="status">Bestenliste wird geladen …</span>
                </div>
            {:else if bestenliste}
                <div class="besten">
                    {#each bestenliste as l (l.titel)}
                        <div class="bl-liste">
                            <h3>{l.titel}</h3>
                            <ol>
                                {#each l.eintraege as e (e.platz)}
                                    <li>
                                        <span class="p">{e.platz}.</span>
                                        <span class="nm">{e.name}</span>
                                        <span class="w">{e.formatiert}</span>
                                    </li>
                                {/each}
                            </ol>
                        </div>
                    {/each}
                </div>
            {:else}
                <p class="leer">Die Bestenliste ist gerade nicht erreichbar. Alle Ranglisten stehen unter <a href="/ranglisten">Ranglisten</a>.</p>
            {/if}
            <div class="smp-knoepfe">
                <a class="knopf zweit" href="/smp">Freischalten</a>
                <a class="textlink-heim" href="/ranglisten">Alle Ranglisten</a>
            </div>
        </section>
    </div>
</div>

<div class="heim-leiste" class:zeigen={leisteAn} aria-hidden={!leisteAn}>
    <a class="knopf" href={einladung} tabindex={leisteAn ? 0 : -1}>Im Discord bewerben</a>
</div>

<style>
    .heim-seite {
        padding: 0 var(--rand);
        max-width: 1360px;
        margin: 0 auto;
        width: 100%;
    }

    /* Vorn */
    .vorn {
        padding: 64px 0 32px;
    }
    .vorn-text {
        display: grid;
        grid-template-columns: minmax(0, 1fr) minmax(0, 540px);
        gap: 16px 64px;
        align-items: end;
        margin-bottom: 56px;
    }
    .satz,
    .heute {
        color: #e0d5c0;
        text-wrap: pretty;
        max-width: 60ch;
    }
    .satz b,
    .heute b {
        color: var(--text);
        font-weight: 700;
    }
    .z {
        font-variant-numeric: tabular-nums;
        border-radius: 4px;
        transition: color 200ms var(--ease), background-color 200ms var(--ease);
    }
    .z.laedt {
        color: transparent;
        background: rgb(242 233 216 / 0.09);
    }
    .heute {
        margin-top: 12px;
    }
    .vorn-rechts .knopf {
        margin-top: 24px;
    }

    .wand2 {
        display: grid;
        grid-template-columns: 3fr 4fr;
        gap: 40px 64px;
        padding: 24px 0 32px;
    }

    /* Brett: Aushang + LostSMP */
    .brett {
        display: grid;
        grid-template-columns: minmax(0, 7fr) minmax(0, 5fr);
        gap: 48px 64px;
        padding: 96px 0 96px;
        align-items: start;
    }
    .smp {
        display: flex;
        flex-direction: column;
        align-items: flex-start;
        gap: 20px;
        padding-top: 24px;
    }
    .smp-text {
        color: #e0d5c0;
        max-width: 46ch;
        text-wrap: pretty;
    }
    .besten {
        width: 100%;
        display: grid;
        gap: 24px;
        margin-top: 8px;
    }
    .bl-liste h3 {
        font-size: var(--h-s);
        font-weight: 700;
        color: var(--leise);
        margin-bottom: 4px;
    }
    .bl-liste ol {
        list-style: none;
        border-top: 1px solid var(--linie);
    }
    .bl-liste li {
        display: grid;
        grid-template-columns: 32px minmax(0, 1fr) auto;
        gap: 8px;
        align-items: baseline;
        padding: 6px 0;
        font-size: var(--h-s);
        border-bottom: 1px solid var(--linie);
    }
    .bl-liste li:first-child {
        font-size: var(--h-m);
        font-weight: 700;
    }
    .p {
        color: var(--leise);
        font-variant-numeric: tabular-nums;
    }
    .nm {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }
    .w {
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
    }
    .skel span {
        display: block;
        border-radius: 4px;
        background: linear-gradient(90deg, rgb(242 233 216 / 0.05) 0%, rgb(242 233 216 / 0.1) 40%, rgb(242 233 216 / 0.05) 80%) 0 0 / 300% 100%;
        animation: skelett-schimmer 1.6s ease-in-out infinite;
    }
    .sk-t {
        width: 45%;
        height: 1em;
        margin: 4px 0 10px;
    }
    .sk-z {
        height: 1em;
        margin: 10px 0 13px;
    }
    .sk-z:first-of-type {
        height: 1.2em;
    }
    .leer {
        color: var(--leise);
    }
    .leer a {
        color: var(--akzent);
        text-decoration: underline;
        text-underline-offset: 4px;
    }
    .smp-knoepfe {
        display: flex;
        flex-wrap: wrap;
        gap: 8px 24px;
        align-items: center;
        margin-top: 4px;
    }
    .textlink-heim {
        display: inline-flex;
        align-items: center;
        min-height: 44px;
        color: var(--akzent);
        font-size: var(--h-s);
        font-weight: 700;
        text-decoration: underline;
        text-decoration-thickness: 1px;
        text-underline-offset: 4px;
    }
    .textlink-heim:hover {
        color: var(--akzent-hell);
    }

    .heim-leiste {
        display: none;
    }

    @media (max-width: 1000px) {
        .vorn {
            padding: 40px 0 16px;
        }
        .vorn-text {
            grid-template-columns: 1fr;
            margin-bottom: 40px;
        }
        .wand2,
        .brett {
            grid-template-columns: 1fr;
        }
        .brett {
            padding: 72px 0 64px;
        }
        .heim-leiste {
            display: block;
            position: fixed;
            left: 0;
            right: 0;
            bottom: 0;
            z-index: 15;
            padding: 12px var(--rand) calc(12px + env(safe-area-inset-bottom));
            background: rgb(28 23 18 / 0.9);
            border-top: 1px solid var(--linie);
            transform: translateY(110%);
            transition: transform 250ms cubic-bezier(0.22, 1, 0.36, 1);
        }
        .heim-leiste.zeigen {
            transform: none;
            transition-duration: 300ms;
        }
        .heim-leiste .knopf {
            width: 100%;
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .heim-leiste,
        .z {
            transition: none;
        }
        .skel span {
            animation: none;
        }
    }
</style>
