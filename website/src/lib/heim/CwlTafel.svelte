<script lang="ts">
    // Die Ehrentafel an der Wand: „Unsere Clans in der Clankriegsliga“.
    // Jede Liga von der besten bis zur schlechtesten besetzten ist eine Sprosse,
    // leere Sprossen dazwischen bleiben blass stehen (so sieht man den Abstand).
    // Die Clans hängen als Messingschilder daran; Messing heißt hier wie überall
    // auf der Seite: antippbar. Höchstens ein Abzeichen: die längste Siegesserie.
    import { createEventDispatcher } from 'svelte';
    import type { Clan, Termin } from './daten';
    import { leiter, serienClan, datumLang, MONAT } from './daten';

    export let clans: Clan[] = [];
    export let laedt = true;
    export let fehler = false;
    export let cwl: Termin | null = null;
    export let heute: Date = new Date();

    // Icons wie auf /coc/cwl (die league_badge_url von Supercell ist ein Platzhalter)
    const ICONS = import.meta.glob('../../assets/Clash Of Clans/CWL Leagues/*.png', {
        eager: true,
        query: '?url',
        import: 'default',
    }) as Record<string, string>;
    const icon = (k: string) => ICONS[`../../assets/Clash Of Clans/CWL Leagues/Icon_HV_CWL_${k}.png`] ?? null;

    $: stufen = leiter(clans);
    $: serie = serienClan(clans);

    // Untertitel aus dem Kalender: läuft die CWL gerade, sagt er das; sonst wann die nächste kommt.
    $: laeuft = cwl && cwl.von <= heute && heute <= cwl.bis;
    $: unterzeile = !cwl
        ? ''
        : laeuft
          ? `Die ${MONAT[cwl.von.getMonth()]}-Liga läuft gerade, bis zum ${cwl.bis.getDate()}. ${MONAT[cwl.bis.getMonth()]}.`
          : `So stehen wir nach der letzten Saison. Die nächste beginnt am ${datumLang(cwl.von)}.`;

    const dispatch = createEventDispatcher<{ navigate: string }>();
    function geh(e: MouseEvent, pfad: string) {
        if (e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        dispatch('navigate', pfad);
    }
</script>

{#if laedt || stufen.length}
    <section class="wand" aria-labelledby="tafel-titel">
        <div class="tafel">
            <div class="kopf-tafel">
                <h2 id="tafel-titel" class="gross">Unsere Clans in der Clankriegsliga</h2>
                <p class="unter-tafel">{unterzeile}</p>
            </div>
            {#if laedt}
                <ol class="sprossen" aria-busy="true">
                    {#each Array(10) as _, i}
                        <li class="sprosse skel" class:leer={i % 3 === 1} aria-hidden="true">
                            <span class="sk-ico"></span><span class="sk-liga"></span>
                            {#if i % 3 !== 1}<span class="sk-schild"></span>{/if}
                        </li>
                    {/each}
                </ol>
                <span class="nur-vorleser" role="status">Ligen werden geladen …</span>
            {:else}
                <ol class="sprossen">
                    {#each stufen as s (s.liga)}
                        <li class="sprosse" class:leer={!s.clans.length}>
                            {#if icon(s.icon)}
                                <img class="ico" src={icon(s.icon)} alt="" width="48" height="48" loading="lazy" />
                            {:else}
                                <span class="ico"></span>
                            {/if}
                            <span class="liga">{s.liga}</span>
                            {#if s.clans.length}
                                <ul class="schilder">
                                    {#each s.clans as c (c.tag)}
                                        <li>
                                            <a class="schild" href={'/' + c.pfad} on:click={(e) => geh(e, c.pfad)}>
                                                {#if c.wappen}<img src={c.wappen.src} srcset={c.wappen.srcset} sizes="32px" width="32" height="32" alt="" loading="lazy" />{/if}
                                                <span>{c.name}</span>
                                            </a>
                                            {#if serie && serie.tag === c.tag}
                                                <span class="serienband">{serie.serie} Siege in Folge</span>
                                            {/if}
                                        </li>
                                    {/each}
                                </ul>
                            {:else}
                                <span class="niemand">kein Clan</span>
                            {/if}
                        </li>
                    {/each}
                </ol>
            {/if}
            <a class="tafel-link" href="/coc/cwl" on:click={(e) => geh(e, 'coc/cwl')}>Zur CWL-Übersicht</a>
        </div>
    </section>
{:else if fehler}
    <!-- Ohne Ligadaten fällt die Tafel weg; die Wimpel oben sagen schon, dass gerade nichts erreichbar ist. -->
{/if}

<style>
    .wand {
        padding: 72px 0 24px;
    }
    /* Holztafel mit dunkler Leiste als Rahmen, flach an der Wand (Schatten in der Farbe des Holzes) */
    .tafel {
        --holz: #2a2019;
        --leiste: #120e0a;
        --gold-linie: rgb(226 181 88 / 0.22);
        max-width: 1040px;
        margin: 0 auto;
        background: var(--holz);
        padding: 48px 56px 32px;
        border-radius: 3px;
        box-shadow:
            inset 0 0 0 1px var(--gold-linie),
            0 0 0 10px var(--leiste),
            0 0 0 11px rgb(242 233 216 / 0.1),
            0 2px 2px 10px rgb(10 7 4 / 0.3),
            0 24px 48px 10px rgb(10 7 4 / 0.35);
    }
    .kopf-tafel {
        text-align: center;
        margin-bottom: 32px;
    }
    .kopf-tafel .gross {
        margin-bottom: 12px;
    }
    .unter-tafel {
        color: var(--leise);
        font-size: var(--h-s);
        max-width: 60ch;
        margin: 0 auto;
        min-height: 1.5em;
        text-wrap: balance;
    }

    .sprossen {
        list-style: none;
        border-top: 1px solid var(--gold-linie);
    }
    .sprosse {
        display: grid;
        grid-template-columns: 48px minmax(180px, 220px) minmax(0, 1fr);
        gap: 8px 24px;
        align-items: center;
        min-height: 72px;
        padding: 12px 0;
        border-bottom: 1px solid var(--gold-linie);
    }
    .sprosse.leer {
        min-height: 56px;
        padding: 4px 0;
    }
    .ico {
        width: 48px;
        height: 48px;
        object-fit: contain;
    }
    .leer .ico {
        width: 36px;
        height: 36px;
        justify-self: center;
        opacity: 0.35;
        filter: grayscale(0.7);
    }
    .liga {
        font-weight: 700;
        font-size: var(--h-s);
    }
    .leer .liga,
    .niemand {
        font-weight: 400;
        color: var(--leise);
    }
    .niemand {
        font-size: var(--h-s);
        opacity: 0.8;
    }

    .schilder {
        list-style: none;
        display: flex;
        flex-wrap: wrap;
        gap: 8px 12px;
        align-items: center;
    }
    .schilder li {
        display: flex;
        align-items: center;
        gap: 12px;
        flex-wrap: wrap;
    }
    /* Messingschild: eingelassen ins Holz, Schrift und Kante in Messing = antippbar */
    .schild {
        display: inline-flex;
        align-items: center;
        gap: 10px;
        min-height: 44px;
        padding: 4px 16px 4px 6px;
        border-radius: 4px;
        background: #1b1510;
        color: var(--akzent);
        font-weight: 700;
        font-size: var(--h-s);
        white-space: nowrap;
        box-shadow:
            inset 0 0 0 1px rgb(226 181 88 / 0.45),
            inset 0 1px 0 rgb(0 0 0 / 0.4);
        transition:
            background 120ms var(--ease),
            box-shadow 120ms var(--ease),
            transform 100ms var(--ease);
    }
    .schild img {
        width: 32px;
        height: 32px;
        object-fit: contain;
    }
    @media (hover: hover) {
        .schild:hover {
            background: #241b13;
            color: var(--akzent-hell);
            box-shadow: inset 0 0 0 1px var(--akzent);
        }
    }
    .schild:active {
        transform: scale(0.97);
    }
    /* Das eine Abzeichen: ein Filzband wie die CoC-Wimpel */
    .serienband {
        display: inline-flex;
        align-items: center;
        min-height: 32px;
        padding: 4px 24px 4px 12px;
        background: #6b2a2c;
        color: var(--text);
        font-size: var(--h-s);
        font-weight: 700;
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
        clip-path: polygon(0 0, 100% 0, calc(100% - 10px) 50%, 100% 100%, 0 100%);
    }

    .tafel-link {
        display: inline-flex;
        align-items: center;
        min-height: 44px;
        margin-top: 16px;
        color: var(--akzent);
        font-size: var(--h-s);
        font-weight: 700;
        text-decoration: underline;
        text-decoration-thickness: 1px;
        text-underline-offset: 4px;
    }
    .tafel-link:hover {
        color: var(--akzent-hell);
    }

    /* Ladezustand in der Form der Sprossen */
    .skel span {
        display: block;
        border-radius: 4px;
        background: linear-gradient(90deg, rgb(242 233 216 / 0.05) 0%, rgb(242 233 216 / 0.1) 40%, rgb(242 233 216 / 0.05) 80%) 0 0 / 300% 100%;
        animation: skelett-schimmer 1.6s ease-in-out infinite;
    }
    .sk-ico {
        width: 40px;
        height: 40px;
        border-radius: 50% !important;
    }
    .sk-liga {
        width: 140px;
        height: 1em;
    }
    .sk-schild {
        width: 132px;
        height: 44px;
    }

    @media (max-width: 700px) {
        .wand {
            padding: 56px 0 8px;
        }
        .tafel {
            padding: 32px 16px 16px;
            margin: 0 6px;
            box-shadow:
                inset 0 0 0 1px var(--gold-linie),
                0 0 0 6px var(--leiste),
                0 0 0 7px rgb(242 233 216 / 0.1),
                0 16px 32px 6px rgb(10 7 4 / 0.35);
        }
        .kopf-tafel {
            text-align: left;
            margin-bottom: 24px;
        }
        .unter-tafel {
            margin: 0;
        }
        .sprosse {
            grid-template-columns: 40px minmax(0, 1fr);
            gap: 8px 12px;
        }
        .ico {
            width: 40px;
            height: 40px;
        }
        .leer .ico {
            width: 32px;
            height: 32px;
        }
        .schilder {
            grid-column: 1 / -1;
            padding-left: 52px;
            padding-bottom: 4px;
        }
        .schild {
            gap: 8px;
            padding: 4px 12px 4px 4px;
        }
        .schild img {
            width: 28px;
            height: 28px;
        }
        .schilder {
            gap: 8px;
        }
        .skel .sk-schild {
            grid-column: 2;
        }
        .leer .niemand {
            display: none;
        }
    }
    @media (prefers-reduced-motion: reduce) {
        .skel span {
            animation: none;
        }
        .schild:active {
            transform: none;
        }
    }
</style>
