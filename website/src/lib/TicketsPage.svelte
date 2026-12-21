<script lang="ts">
    import { onMount, tick } from 'svelte';
    import { user, loading as authLoading, login } from './auth';
    import TicketVerwaltung from './TicketVerwaltung.svelte';
    import Skelett from './Skelett.svelte';
    import { discordIdAus } from './suche';
    import { formatiere } from './formatierung';
    import {
        ticketGuilds,
        ladeTicketGuilds,
        ladeStats,
        ladePanels,
        ladeTickets,
        ladeDetail,
        ladeLegacy,
        ladeVerwaltungGuilds,
        zeit,
        datum,
        alsDatum,
        groesse,
        erwaehnungen,
        webadresse,
        namenAusTicket,
        type TicketGuild,
        type TicketStats,
        type TicketPanel,
        type TicketRow,
        type TicketDetail,
        type TicketMessage,
        type LegacyRow,
        type VerwaltungGuild,
    } from './tickets';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string;

    const PRO_SEITE = 25;

    let guild: TicketGuild | null = null;
    let reiter: 'offen' | 'alle' | 'altdaten' | 'verwaltung' = 'offen';

    // Server, deren Panels/Menüs der Nutzer verwalten darf. Eigene Liste,
    // weil Verwalten und Lesen beim Bot getrennte Rechte sind.
    let verwaltungGuilds: VerwaltungGuild[] = [];
    let verwaltungGeladen = false;

    let stats: TicketStats | null = null;
    let panels: TicketPanel[] = [];

    let zeilen: TicketRow[] = [];
    let gesamt = 0;
    let seite = 0;
    let suche = '';
    let sucheEntwurf = '';

    let altdaten: LegacyRow[] = [];
    let altdatenGesamt = 0;
    let altdatenSeite = 0;

    let detail: TicketDetail | null = null;
    $: namen = namenAusTicket(detail);
    let detailLaedt = false;
    // Zeile, auf die geklickt wurde: Ihr Kopf steht sofort da, der Verlauf kommt nach
    // (vorher erschien ein Kreisel ganz unten unter der Liste, oft außer Sicht).
    let detailVorschau: TicketRow | null = null;
    // Wo die Liste stand, bevor ein Ticket geöffnet wurde – „Alle Tickets“ springt dorthin zurück.
    let listenScroll = 0;
    // Liste lädt neu (Reiter, Suche, Blättern): alte Zeilen bleiben gedimmt stehen statt zu verschwinden.
    let listeLaedt = false;

    let laedt = true;
    let fehler: string | null = null;

    // Laufnummern je Abfrageart: kommt eine Antwort an, nachdem schon eine
    // neuere losgeschickt wurde (Server gewechselt, weitergeblättert), wird sie
    // verworfen. Sonst stünden Tickets des vorigen Servers unter dem neuen,
    // samt Links in den falschen Server.
    let listeNr = 0;
    let altdatenNr = 0;
    let detailNr = 0;
    let allesNr = 0;

    // Der Status-Filter hängt am Reiter, nicht an einem eigenen Bedienelement:
    // "offen" ist der Alltagsblick, "alle" der Nachschlageblick.
    $: status = reiter === 'offen' ? 'open' : '';

    onMount(async () => {
        const [, vw] = await Promise.all([
            ladeTicketGuilds(apiBaseUrl),
            ladeVerwaltungGuilds(apiBaseUrl),
        ]);
        verwaltungGuilds = vw;
        verwaltungGeladen = true;
        const liste = alleGuilds($ticketGuilds, verwaltungGuilds);
        if (liste.length > 0) {
            await serverWechseln(liste[0]);
        } else {
            laedt = false;
        }
    });

    /** Lesbare Server zuerst, danach solche, die man nur verwalten darf. */
    function alleGuilds(
        lesbar: TicketGuild[] | null,
        verwaltbar: VerwaltungGuild[],
    ): TicketGuild[] {
        const liste = [...(lesbar ?? [])];
        for (const v of verwaltbar) {
            if (!liste.some((g) => g.id === v.id)) liste.push({ ...v, panels: 0 });
        }
        return liste;
    }

    function nurVerwalten(g: TicketGuild | null): boolean {
        return !!g && !($ticketGuilds ?? []).some((t) => t.id === g.id);
    }

    async function serverWechseln(g: TicketGuild) {
        guild = g;
        detailSchliessen();
        allesNr++;
        seite = 0;
        altdatenSeite = 0;
        zeilen = [];
        gesamt = 0;
        altdaten = [];
        altdatenGesamt = 0;
        fehler = null;
        const verwalten = verwaltungGuilds.some((v) => v.id === g.id);
        if (nurVerwalten(g)) {
            // Lesen darf er hier nicht; die Ticket-Abfragen endeten nur in 403.
            reiter = 'verwaltung';
            stats = null;
            panels = [];
            laedt = false;
            return;
        }
        if (reiter === 'verwaltung' && !verwalten) reiter = 'offen';
        await alles();
    }

    async function alles() {
        if (!guild) return;
        const nr = ++allesNr;
        laedt = true;
        fehler = null;
        try {
            const [s, p] = await Promise.all([
                ladeStats(apiBaseUrl, guild.id),
                ladePanels(apiBaseUrl, guild.id),
            ]);
            if (nr !== allesNr) return;
            stats = s;
            panels = p.items;
            // Auf dem Altdaten-Reiter die Altdaten des neuen Servers holen,
            // nicht die Ticketliste – sonst blieben die des vorigen stehen.
            if (reiter === 'altdaten') await listeAltdaten();
            else await liste();
        } catch (e) {
            if (nr === allesNr) fehler = e instanceof Error ? e.message : 'Unbekannter Fehler';
        } finally {
            if (nr === allesNr) laedt = false;
        }
    }

    async function liste() {
        if (!guild) return;
        const nr = ++listeNr;
        listeLaedt = true;
        try {
            const res = await ladeTickets(apiBaseUrl, guild.id, {
                status,
                q: suche,
                limit: PRO_SEITE,
                offset: seite * PRO_SEITE,
            });
            if (nr !== listeNr) return;
            zeilen = res.items;
            gesamt = res.total;
        } catch (e) {
            if (nr === listeNr) fehler = e instanceof Error ? e.message : 'Unbekannter Fehler';
        } finally {
            if (nr === listeNr) listeLaedt = false;
        }
    }

    async function listeAltdaten() {
        if (!guild) return;
        const nr = ++altdatenNr;
        listeLaedt = true;
        try {
            const res = await ladeLegacy(
                apiBaseUrl,
                guild.id,
                PRO_SEITE,
                altdatenSeite * PRO_SEITE,
            );
            if (nr !== altdatenNr) return;
            altdaten = res.items;
            altdatenGesamt = res.total;
        } catch (e) {
            if (nr === altdatenNr) fehler = e instanceof Error ? e.message : 'Unbekannter Fehler';
        } finally {
            if (nr === altdatenNr) listeLaedt = false;
        }
    }

    async function reiterWechseln(neu: typeof reiter) {
        reiter = neu;
        detailSchliessen();
        if (neu === 'verwaltung') return;
        // Der Status-Filter hängt reaktiv am Reiter; erst nach dem Update abfragen.
        await tick();
        if (neu === 'altdaten') {
            altdatenSeite = 0;
            await listeAltdaten();
        } else {
            seite = 0;
            await liste();
        }
    }

    async function suchen() {
        // Kopierte Erwähnung <@…> oder ID mit Leerzeichen gilt als ID
        suche = /^<@!?\d+>$|^[\d\s]{17,}$/.test(sucheEntwurf.trim())
            ? discordIdAus(sucheEntwurf)
            : sucheEntwurf.trim();
        seite = 0;
        await liste();
    }

    async function sucheLeeren() {
        sucheEntwurf = '';
        await suchen();
    }

    async function blaettern(richtung: number) {
        if (reiter === 'altdaten') {
            altdatenSeite = Math.max(0, altdatenSeite + richtung);
            await listeAltdaten();
        } else {
            seite = Math.max(0, seite + richtung);
            await liste();
        }
    }

    /** Schließt die Detailansicht; eine noch laufende Abfrage öffnet sie nicht wieder. */
    function detailSchliessen() {
        const warOffen = !!(detail || detailVorschau);
        detailNr++;
        detail = null;
        detailVorschau = null;
        detailLaedt = false;
        // zurück an die Stelle der Liste, an der man war
        if (warOffen) tick().then(() => window.scrollTo({ top: listenScroll, behavior: 'instant' }));
    }

    async function oeffnen(z: TicketRow) {
        const id = z.id;
        const nr = ++detailNr;
        if (!detail && !detailVorschau) listenScroll = window.scrollY;
        detailVorschau = z;
        detailLaedt = true;
        await tick();
        window.scrollTo({ top: 0, behavior: 'instant' });
        try {
            const d = await ladeDetail(apiBaseUrl, id);
            if (nr === detailNr) detail = d;
        } catch (e) {
            if (nr === detailNr) {
                fehler = e instanceof Error ? e.message : 'Unbekannter Fehler';
                detailVorschau = null;
            }
        } finally {
            if (nr === detailNr) detailLaedt = false;
        }
    }

    function statusText(s: string): string {
        return s === 'open' ? 'offen' : s === 'deleted' ? 'gelöscht' : 'geschlossen';
    }

    function discordLink(channelId: string): string {
        return `https://discord.com/channels/${guild?.id}/${channelId}`;
    }

    function altdatenLink(z: LegacyRow): string {
        return `https://discord.com/channels/${guild?.id}/${z.log_channel_id}/${z.log_message_id}`;
    }

    // Höchster Tageswert als Bezugsgröße der Balken. Mindestens 1, sonst
    // teilt eine ruhige Woche durch null.
    $: spitze = Math.max(1, ...(stats?.per_day ?? []).map((t) => t.count));

    $: seitenZahl =
        reiter === 'altdaten'
            ? Math.ceil(altdatenGesamt / PRO_SEITE)
            : Math.ceil(gesamt / PRO_SEITE);
    $: aktuelleSeite = reiter === 'altdaten' ? altdatenSeite : seite;

    $: serverListe = alleGuilds($ticketGuilds, verwaltungGuilds);
    $: darfVerwalten = !!guild && verwaltungGuilds.some((v) => v.id === guild?.id);
    $: nurVerwaltung = nurVerwalten(guild);

    // --- Darstellung des Verlaufs ------------------------------------------

    function tagKey(d: Date): string {
        return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
    }

    function uhr(roh: string): string {
        const d = alsDatum(roh);
        return Number.isNaN(d.getTime())
            ? zeit(roh)
            : d.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
    }

    function tagText(d: Date): string {
        return d.toLocaleDateString('de-DE', {
            weekday: 'long',
            day: 'numeric',
            month: 'long',
            year: 'numeric',
        });
    }

    interface VerlaufZeile {
        m: TicketMessage;
        tag: string | null;
        kopf: boolean;
    }

    /** Tageszeilen einfügen; Nachrichten desselben Autors binnen 7 Minuten hängen sich an die vorige. */
    function baueVerlauf(liste: TicketMessage[]): VerlaufZeile[] {
        const aus: VerlaufZeile[] = [];
        let letzterTag = '';
        let letzte: { id: string; zeit: number } | null = null;
        for (const m of liste) {
            const d = alsDatum(m.sent_at ?? '');
            const gueltig = !Number.isNaN(d.getTime());
            const key = gueltig ? tagKey(d) : '';
            const neuerTag = gueltig && key !== letzterTag;
            if (neuerTag) letzterTag = key;
            const t = gueltig ? d.getTime() : 0;
            const kopf =
                neuerTag ||
                !letzte ||
                letzte.id !== m.author_id ||
                !gueltig ||
                t - letzte.zeit > 7 * 60 * 1000;
            aus.push({ m, tag: neuerTag ? tagText(d) : null, kopf });
            letzte = { id: m.author_id, zeit: t };
        }
        return aus;
    }

    function initiale(name: string): string {
        const z = Array.from((name || '?').replace(/^[^\p{L}\p{N}]+/u, ''))[0];
        return (z ?? '?').toUpperCase();
    }

    /** Ruhiger, aber unterscheidbarer Farbton je Autor. */
    function farbton(id: string, name: string): number {
        let h = 0;
        for (const c of id + name) h = (h * 31 + c.charCodeAt(0)) % 360;
        return h;
    }

    $: verlauf = baueVerlauf(detail?.messages ?? []);
</script>

<div class="tickets-page">
    {#if $authLoading}
        <section class="seitenkopf">
            <h1 class="d">Tickets</h1>
            <p class="neben">Was du hier siehst, entspricht deinen Rollen auf Discord.</p>
        </section>
        <div class="bereich"><Skelett anzahl={6} rund={false} titel="Tickets werden geladen" /></div>
    {:else if !$user}
        <section class="seitenkopf">
            <h1 class="d">Tickets</h1>
            <p class="neben">
                Das Ticket-Dashboard zeigt dir genau die Bereiche, die du auch in Discord siehst.
                Dafür musst du angemeldet sein.
            </p>
        </section>
        <div class="bereich">
            <button class="knopf" on:click={login}>Mit Discord anmelden</button>
        </div>
    {:else if $ticketGuilds !== null && $ticketGuilds.length === 0 && verwaltungGeladen && verwaltungGuilds.length === 0}
        <section class="seitenkopf">
            <h1 class="d">Kein <span class="eis">Zugriff</span></h1>
            <p class="neben">
                Tickets sieht nur, wer in Discord die entsprechende Team-Rolle trägt. Das Dashboard
                fragt den Ticket-Bot, und der prüft deine echten Rollen.
            </p>
        </section>
    {:else}
        {#if !detail && !detailVorschau}
            <section class="seitenkopf">
                <h1 class="d">Tickets</h1>
                <p class="neben">Was du hier siehst, entspricht deinen Rollen auf Discord.</p>
            </section>
        {/if}

        {#if serverListe.length > 1 && !detail && !detailVorschau}
            <div class="server-wahl bereich" role="group" aria-label="Server">
                {#each serverListe as g (g.id)}
                    <button
                        class="server"
                        class:aktiv={guild?.id === g.id}
                        aria-pressed={guild?.id === g.id}
                        on:click={() => serverWechseln(g)}
                    >
                        {#if g.icon}<img src={g.icon} alt="" />{/if}
                        {g.name}
                        {#if guild?.id === g.id}<svg class="haken" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>{/if}
                    </button>
                {/each}
            </div>
        {/if}

        {#if fehler}
            <div class="bereich">
                <div class="fehler fehlerzeile">
                    <span>{fehler}</span>
                    <button class="textlink" on:click={alles}>Erneut versuchen</button>
                </div>
            </div>
        {/if}

        {#if laedt}
            <!-- Platzhalter in der Form der Übersicht: Kennzahlen, Reiter, Zeilen -->
            <div class="bereich kennzahlen sk-kennzahlen skelett" aria-hidden="true">
                {#each Array(4) as _}
                    <div class="zahl"><span class="sk sk-wert"></span><span class="sk sk-name"></span></div>
                {/each}
            </div>
            <div class="bereich"><Skelett anzahl={6} rund={false} titel="Tickets werden geladen" /></div>
        {:else if detailVorschau && !detail}
            <!-- Ticket angeklickt, Verlauf kommt noch: Kopf aus der Zeile, Nachrichten als Platzhalter -->
            <div class="verlauf">
                <div class="verlauf-kopf bereich">
                    <button class="textlink zurueck" on:click={detailSchliessen}>
                        <span aria-hidden="true">←</span> Alle Tickets
                    </button>
                    <h2>{detailVorschau.channel_name}</h2>
                    <dl>
                        <div><dt>Bereich</dt><dd>{detailVorschau.panel ?? '—'}</dd></div>
                        <div><dt>Eröffner</dt><dd>{detailVorschau.owner_name ?? detailVorschau.owner_id}</dd></div>
                        <div>
                            <dt>Status</dt>
                            <dd class:eis={detailVorschau.status === 'open'}>{statusText(detailVorschau.status)}</dd>
                        </div>
                        <div><dt>Geöffnet</dt><dd class="mono">{zeit(detailVorschau.opened_at)}</dd></div>
                    </dl>
                </div>
                <div class="bereich"><Skelett anzahl={5} titel="Verlauf wird geladen" /></div>
            </div>
        {:else if detail}
            <!-- Verlauf eines einzelnen Tickets: eigene Ansicht -->
            <div class="verlauf">
                <div class="verlauf-kopf bereich">
                    <button class="textlink zurueck" on:click={detailSchliessen}>
                        <span aria-hidden="true">←</span> Alle Tickets
                    </button>
                    <h2>{detail.ticket.channel_name}</h2>
                    <dl>
                        <div>
                            <dt>Bereich</dt>
                            <dd>{detail.ticket.panel ?? '—'}</dd>
                        </div>
                        <div>
                            <dt>Eröffner</dt>
                            <dd>{detail.ticket.owner_name ?? detail.ticket.owner_id}</dd>
                        </div>
                        <div>
                            <dt>Status</dt>
                            <dd class:eis={detail.ticket.status === 'open'}>
                                {statusText(detail.ticket.status)}
                            </dd>
                        </div>
                        <div>
                            <dt>Geöffnet</dt>
                            <dd class="mono">{zeit(detail.ticket.opened_at)}</dd>
                        </div>
                        {#if detail.ticket.closed_at && detail.ticket.closed_at !== 'null'}
                            <div>
                                <dt>Geschlossen</dt>
                                <dd class="mono">{zeit(detail.ticket.closed_at)}</dd>
                            </div>
                        {/if}
                        <div>
                            <dt>Nachrichten</dt>
                            <dd class="mono">{detail.messages.length}</dd>
                        </div>
                    </dl>
                    <a
                        class="textlink"
                        href={discordLink(detail.ticket.channel_id)}
                        target="_blank"
                        rel="noreferrer">In Discord öffnen ↗</a
                    >
                </div>

                {#if detail.messages.length === 0}
                    <p class="hinweis bereich">
                        Für dieses Ticket wurde kein Verlauf aufgezeichnet. Bei Tickets, die vor der
                        Umstellung geschlossen wurden, ist das normal — deren Verlauf liegt weiterhin
                        als Ticket-Tool-Transcript im Log-Kanal.
                    </p>
                {/if}

                <div class="nachrichten">
                    {#each verlauf as z, i (i)}
                        {@const m = z.m}
                        {#if z.tag}
                            <div class="tageszeile"><span>{z.tag}</span></div>
                        {/if}
                        <article class="msg" class:mit-kopf={z.kopf} class:geloescht={m.deleted}>
                            <div class="msg-links">
                                {#if z.kopf}
                                    <span
                                        class="avatar"
                                        style="--h: {farbton(m.author_id, m.author_name)}"
                                        aria-hidden="true">{initiale(m.author_name)}</span
                                    >
                                {:else}
                                    <time class="mono nebenzeit">{uhr(m.sent_at)}</time>
                                {/if}
                            </div>
                            <div class="msg-inhalt">
                                {#if z.kopf}
                                    <div class="msg-kopf">
                                        <span class="autor">{m.author_name}</span>
                                        {#if m.bot}<span class="bot">Bot</span>{/if}
                                        <time class="mono">{uhr(m.sent_at)}</time>
                                        {#if m.edited}<span class="marke">bearbeitet</span>{/if}
                                        {#if m.deleted}<span class="marke rot">später gelöscht</span>{/if}
                                    </div>
                                {:else if m.edited || m.deleted}
                                    <div class="msg-kopf">
                                        {#if m.edited}<span class="marke">bearbeitet</span>{/if}
                                        {#if m.deleted}<span class="marke rot">später gelöscht</span>{/if}
                                    </div>
                                {/if}
                                {#if m.content}
                                    <p class="text">{@html formatiere(erwaehnungen(m.content, namen))}</p>
                                {/if}
                                {#each m.embeds ?? [] as e, ei (ei)}
                                    <div class="embed">
                                        {#if e.author}<div class="e-leise">{e.author}</div>{/if}
                                        {#if e.title}
                                            <div class="e-titel">
                                                {#if webadresse(e.url)}
                                                    <a href={webadresse(e.url)} target="_blank" rel="noreferrer">{e.title}</a>
                                                {:else}{e.title}{/if}
                                            </div>
                                        {/if}
                                        {#if e.description}
                                            <p class="text">{@html formatiere(erwaehnungen(e.description, namen))}</p>
                                        {/if}
                                        {#each e.fields ?? [] as f, fi (fi)}
                                            <div class="e-feld">
                                                <b>{f.name}</b>
                                                <p class="text">{@html formatiere(erwaehnungen(f.value, namen))}</p>
                                            </div>
                                        {/each}
                                        {#each [e.image, e.thumbnail] as bild, bi (bi)}
                                            {#if webadresse(bild)}
                                                <a class="anhang" href={webadresse(bild)} target="_blank" rel="noreferrer">Bild im Embed</a>
                                            {/if}
                                        {/each}
                                        {#if e.footer}<div class="e-leise e-fuss">{e.footer}</div>{/if}
                                    </div>
                                {/each}
                                {#each m.attachments as a (a.filename + a.url)}
                                    {#if a.url && a.content_type?.startsWith('image/')}
                                        <a href={a.url} target="_blank" rel="noreferrer">
                                            <img class="anhang-bild" src={a.url} alt={a.filename} loading="lazy" />
                                        </a>
                                    {:else if a.url}
                                        <a class="anhang" href={a.url} target="_blank" rel="noreferrer">
                                            {a.filename}
                                            <span class="mono">{groesse(a.size)}</span>
                                        </a>
                                    {:else}
                                        <span class="anhang fehlt">{a.filename} — Link nicht abrufbar</span>
                                    {/if}
                                {/each}
                            </div>
                        </article>
                    {/each}
                </div>
            </div>
        {:else}
            <!-- Übersicht -->
            {#if reiter !== 'verwaltung' && stats?.visible}
                <div class="bereich kennzahlen">
                    <div class="zahl">
                        <span class="wert mono">{stats.open}</span>
                        <span class="name">offen</span>
                    </div>
                    <div class="zahl" class:wichtig={(stats.unclaimed ?? 0) > 0}>
                        <span class="wert mono">{stats.unclaimed}</span>
                        <span class="name">unbeansprucht</span>
                    </div>
                    <div class="zahl">
                        <span class="wert mono">{stats.closed}</span>
                        <span class="name">geschlossen</span>
                    </div>
                    <div class="zahl">
                        <span class="wert mono">{stats.legacy}</span>
                        <span class="name">aus Ticket Tool</span>
                    </div>
                </div>
            {/if}

            <div class="reiter viele" role="tablist">
                {#if !nurVerwaltung}
                    <button role="tab" aria-selected={reiter === 'offen'} class:aktiv={reiter === 'offen'} on:click={() => reiterWechseln('offen')}>Offen</button>
                    <button role="tab" aria-selected={reiter === 'alle'} class:aktiv={reiter === 'alle'} on:click={() => reiterWechseln('alle')}>Alle</button>
                    <button role="tab" aria-selected={reiter === 'altdaten'} class:aktiv={reiter === 'altdaten'} on:click={() => reiterWechseln('altdaten')}>Aus Ticket Tool</button>
                {/if}
                {#if darfVerwalten}
                    <button role="tab" aria-selected={reiter === 'verwaltung'} class:aktiv={reiter === 'verwaltung'} on:click={() => reiterWechseln('verwaltung')}>Verwaltung</button>
                {/if}
            </div>

            <div class="bereich">
                {#if reiter === 'verwaltung' && guild}
                    <TicketVerwaltung {apiBaseUrl} guildId={guild.id} {theme} />
                {:else if reiter === 'altdaten'}
                    <p class="hinweis kurz">
                        Diese Transcripts stammen aus Ticket Tool und liegen weiterhin als Datei im
                        jeweiligen Log-Kanal. Der Bot führt nur ein Verzeichnis darüber — der Link geht
                        direkt zur Nachricht in Discord.
                    </p>
                    {#if altdaten.length > 0}
                        <ul class="liste" class:wird-neu={listeLaedt} aria-busy={listeLaedt}>
                            {#each altdaten as z (z.log_message_id)}
                                <li class="tz alt">
                                    <a class="tz-haupt" href={altdatenLink(z)} target="_blank" rel="noreferrer">
                                        <span class="tz-titel">{z.ticket_name}</span>
                                        <span class="tz-bereich">{z.panel ?? '—'}</span>
                                        <span class="tz-zeit mono">{zeit(z.closed_at)}</span>
                                        <span class="tz-groesse mono">{groesse(z.size)}</span>
                                        <span class="tz-pfeil" aria-hidden="true">↗</span>
                                    </a>
                                </li>
                            {/each}
                        </ul>
                    {:else if listeLaedt}
                        <Skelett anzahl={5} rund={false} titel="Transcripts werden geladen" />
                    {:else}
                        <p class="hinweis">Für diesen Server liegen keine Transcripts aus Ticket Tool vor.</p>
                    {/if}
                {:else}
                    <form class="suche" on:submit|preventDefault={suchen}>
                        <label class="feld">
                            <span class="etikett">Suche</span>
                            <input type="search" placeholder="Kanalname oder Discord-ID" bind:value={sucheEntwurf} />
                        </label>
                        <button class="knopf zweit klein" class:arbeitet={listeLaedt && !!sucheEntwurf.trim()} type="submit">Suchen</button>
                    </form>

                    {#if zeilen.length > 0}
                        <ul class="liste" class:wird-neu={listeLaedt} aria-busy={listeLaedt}>
                            {#each zeilen as z (z.id)}
                                <li class="tz">
                                    <button class="tz-haupt" on:click={() => oeffnen(z)}>
                                        <span class="tz-titel">
                                            <b>{z.channel_name}</b>
                                            <span class="tz-sub">
                                                {z.owner_name ?? z.owner_id}
                                                {#if z.status === 'open'}
                                                    ·
                                                    {#if z.claimed_by}
                                                        betreut von {z.claimed_by_name ?? z.claimed_by}
                                                    {:else}
                                                        <span class="eis">niemand zuständig</span>
                                                    {/if}
                                                {/if}
                                            </span>
                                        </span>
                                        <span class="tz-bereich">{z.panel ?? '—'}</span>
                                        <span class="tz-status" class:eis={z.status === 'open'}>{statusText(z.status)}</span>
                                        <span class="tz-zeit mono">{zeit(z.opened_at)}</span>
                                    </button>
                                    <a
                                        class="tz-dc"
                                        href={discordLink(z.channel_id)}
                                        target="_blank"
                                        rel="noreferrer"
                                        aria-label="{z.channel_name} in Discord öffnen">↗</a
                                    >
                                </li>
                            {/each}
                        </ul>
                    {:else if listeLaedt}
                        <Skelett anzahl={5} rund={false} titel="Tickets werden geladen" />
                    {:else if suche}
                        <div class="leer">
                            <p class="hinweis">Kein Ticket passt zu „{suche}“. Gesucht wird im Kanalnamen (auch Teile, etwa die Nummer) und nach der Discord-ID des Eröffners.</p>
                            <button class="knopf zweit klein" on:click={sucheLeeren}>Suche zurücksetzen</button>
                        </div>
                    {:else if reiter === 'offen'}
                        <div class="leer">
                            <p class="hinweis">Gerade ist kein Ticket offen. Geschlossene findest du unter „Alle“.</p>
                            <button class="knopf zweit klein" on:click={() => reiterWechseln('alle')}>Alle Tickets zeigen</button>
                        </div>
                    {:else}
                        <p class="hinweis">Hier wurde noch kein Ticket eröffnet. Sobald jemand auf Discord eins aufmacht, steht es hier.</p>
                    {/if}
                {/if}

                {#if reiter !== 'verwaltung' && seitenZahl > 1}
                    <div class="blaettern">
                        <button class="knopf zweit klein" disabled={aktuelleSeite === 0} on:click={() => blaettern(-1)}>← Zurück</button>
                        <span class="mono">{aktuelleSeite + 1} / {seitenZahl}</span>
                        <button class="knopf zweit klein" disabled={aktuelleSeite + 1 >= seitenZahl} on:click={() => blaettern(1)}>Weiter →</button>
                    </div>
                {/if}
            </div>

            {#if reiter !== 'verwaltung' && reiter !== 'altdaten'}
                {#if panels.length > 0}
                    <section class="bereich auswertung">
                        <h2>Bereiche</h2>
                        <ul class="liste">
                            {#each panels as p (p.id)}
                                <li class="panelzeile" class:still={!p.active}>
                                    <span class="panel-name">{p.name}{#if !p.active}<span class="leise"> · stillgelegt</span>{/if}</span>
                                    <span class="mono leise"><b class="offen-zahl">{p.open}</b> offen · {p.total} gesamt</span>
                                </li>
                            {/each}
                        </ul>
                    </section>
                {/if}

                {#if stats?.visible && (stats.per_day ?? []).length > 0}
                    <section class="bereich auswertung">
                        <h2>Eröffnet in den letzten 30 Tagen</h2>
                        <div class="kurve">
                            {#each stats.per_day ?? [] as tag (tag.day)}
                                <div class="balken" title="{tag.day}: {tag.count}">
                                    <div class="fuellung" style="height: {(tag.count / spitze) * 100}%"></div>
                                    <span class="tag mono">{datum(tag.day)}</span>
                                </div>
                            {/each}
                        </div>
                    </section>
                {/if}
            {/if}
        {/if}

    {/if}
</div>

<style>
    /* Liste wird neu geholt: alte Zeilen gedimmt stehen lassen (erst nach 150 ms, damit schnelle Antworten nicht flackern) */
    .wird-neu {
        opacity: 0.45;
        transition: opacity var(--t-fast) var(--ease) 150ms;
    }
    .leer {
        display: grid;
        justify-items: start;
        gap: 4px;
        padding-bottom: 16px;
    }
    .leer .hinweis {
        max-width: 60ch;
        padding-bottom: 8px;
    }
    .sk-kennzahlen .zahl {
        gap: 10px;
    }
    .sk-wert {
        height: 34px;
        width: 56px;
    }
    .sk-name {
        height: 12px;
        width: 88px;
    }
    .tickets-page {
        min-height: 60vh;
        padding-bottom: 96px;
    }
    .bereich {
        padding: 24px var(--rand) 0;
    }
    .fehlerzeile {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        margin: 0;
    }

    /* --- Serverwahl -------------------------------------------------- */
    .server-wahl {
        display: flex;
        gap: 8px;
        flex-wrap: wrap;
    }
    .server {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        min-height: 44px;
        padding: 0 16px;
        border-radius: 999px;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        color: var(--leise);
        font-size: 0.9375rem;
    }
    .server:hover {
        color: var(--text);
    }
    .server img {
        width: 22px;
        height: 22px;
        border-radius: 50%;
    }
    .server .haken {
        width: 14px;
        height: 14px;
        color: var(--akzent);
    }
    .server.aktiv {
        color: var(--text);
        box-shadow: inset 0 0 0 2px var(--akzent);
        background: rgba(0, 207, 255, 0.06);
    }

    /* --- Kennzahlen: Zahl groß, Etikett klein, nur Haarlinien -------- */
    .kennzahlen {
        display: grid;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        padding-bottom: 24px;
    }
    .zahl {
        display: flex;
        flex-direction: column;
        gap: 4px;
        padding: 0 16px;
        border-left: 1px solid var(--linie);
    }
    .zahl:first-child {
        border-left: 0;
        padding-left: 0;
    }
    .zahl .wert {
        font-size: var(--t-zahl);
        line-height: 1;
        letter-spacing: -0.02em;
    }
    .zahl.wichtig .wert {
        color: var(--eis);
    }
    .zahl .name {
        color: var(--leise);
        font-size: var(--t-s);
    }

    /* --- Reiter: Grundstil bringt .reiter mit ------------------------ */
    .tickets-page :global(.reiter) {
        margin-top: 8px;
    }

    /* --- Suche ------------------------------------------------------- */
    .suche {
        display: flex;
        align-items: flex-end;
        gap: 16px;
        margin-bottom: 8px;
    }
    .suche .feld {
        flex: 1;
        min-width: 0;
        padding: 8px 0;
    }
    .suche input {
        font-size: 1.0625rem;
    }
    .suche .knopf {
        margin-bottom: 8px;
    }
    .kurz {
        padding-top: 0;
        max-width: 76ch;
    }

    /* --- Ticketliste wie ein Posteingang ----------------------------- */
    .tz {
        display: grid;
        grid-template-columns: minmax(0, 1fr) 44px;
        align-items: center;
        border-bottom: 1px solid var(--linie);
    }
    .tz.alt {
        grid-template-columns: minmax(0, 1fr);
    }
    .tz-haupt {
        display: grid;
        grid-template-columns: minmax(0, 1fr) 180px 110px 150px;
        gap: 16px;
        align-items: center;
        min-height: 64px;
        padding: 12px 12px;
        margin: 0 -12px;
        text-align: left;
        border-radius: var(--radius);
        transition: background var(--t-base) var(--ease);
    }
    .tz.alt .tz-haupt {
        grid-template-columns: minmax(0, 1fr) 180px 150px 80px 20px;
    }
    .tz-haupt:hover {
        background: rgba(255, 255, 255, 0.04);
    }
    .tz-titel {
        display: flex;
        flex-direction: column;
        gap: 2px;
        min-width: 0;
        font-weight: 600;
    }
    .tz.alt .tz-titel {
        font-weight: 600;
        overflow-wrap: anywhere;
    }
    .tz-titel b {
        font-size: 1.0625rem;
        font-weight: 600;
        overflow-wrap: anywhere;
    }
    .tz-sub {
        font-weight: 400;
        font-size: var(--t-s);
        color: var(--leise);
    }
    .tz-bereich,
    .tz-status,
    .tz-groesse {
        font-size: 0.9375rem;
        color: var(--leise);
        overflow-wrap: anywhere;
    }
    .tz-status.eis {
        color: var(--eis);
    }
    .tz-zeit {
        color: var(--leise);
        text-align: right;
    }
    .tz-groesse {
        text-align: right;
    }
    .tz-pfeil {
        color: var(--leise);
    }
    .tz-dc {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        min-width: 44px;
        min-height: 44px;
        color: var(--leise);
    }
    .tz-dc:hover {
        color: var(--akzent);
    }
    .hinweis {
        padding: 24px 0;
    }

    .blaettern {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 16px;
        margin-top: 24px;
        color: var(--leise);
    }
    .blaettern .knopf:disabled {
        opacity: 0.35;
        pointer-events: none;
    }

    /* --- Auswertung unter der Liste ---------------------------------- */
    .auswertung {
        padding-top: 64px;
    }
    .auswertung h2 {
        font-size: var(--t-l);
        font-weight: 600;
        margin-bottom: 16px;
    }
    .panelzeile {
        display: flex;
        justify-content: space-between;
        gap: 16px;
        align-items: center;
        min-height: 48px;
        padding: 8px 0;
        border-bottom: 1px solid var(--linie);
    }
    .panelzeile.still .panel-name {
        color: var(--leise);
    }
    .panel-name {
        font-weight: 500;
    }
    .offen-zahl {
        color: var(--eis);
        font-weight: 400;
    }

    .kurve {
        display: flex;
        align-items: flex-end;
        gap: 3px;
        height: 120px;
        padding-bottom: 24px;
        position: relative;
    }
    .balken {
        flex: 1;
        height: 100%;
        display: flex;
        align-items: flex-end;
        position: relative;
        min-width: 4px;
    }
    .fuellung {
        width: 100%;
        background: var(--eis);
        opacity: 0.7;
        border-radius: 2px 2px 0 0;
        min-height: 2px;
    }
    .balken .tag {
        position: absolute;
        bottom: -22px;
        left: 50%;
        transform: translateX(-50%);
        font-size: 0.6875rem;
        color: var(--leise);
        white-space: nowrap;
    }
    /* Bei 30 Balken überlappen die Beschriftungen — nur jede fünfte zeigen. */
    .balken:not(:nth-child(5n + 1)) .tag {
        display: none;
    }

    /* --- Verlauf ----------------------------------------------------- */
    .verlauf-kopf {
        padding-top: 24px;
        padding-bottom: 24px;
        border-bottom: 1px solid var(--linie);
    }
    .zurueck {
        margin-left: -8px;
        padding: 0 8px;
    }
    .verlauf-kopf h2 {
        font-size: var(--t-xl);
        font-weight: 600;
        letter-spacing: -0.02em;
        line-height: 1.1;
        margin: 8px 0 16px;
        overflow-wrap: anywhere;
    }
    .verlauf-kopf dl {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
        gap: 16px 24px;
        margin-bottom: 8px;
    }
    .verlauf-kopf dt {
        color: var(--leise);
        font-size: var(--t-s);
    }
    .verlauf-kopf dd {
        margin: 2px 0 0;
    }

    .nachrichten {
        padding: 16px 0 0;
        max-width: 900px;
    }
    .tageszeile {
        display: flex;
        align-items: center;
        gap: 16px;
        margin: 24px var(--rand) 8px;
        color: var(--leise);
        font-size: 0.8125rem;
    }
    .tageszeile::before,
    .tageszeile::after {
        content: '';
        flex: 1;
        height: 1px;
        background: var(--linie);
    }
    .msg {
        display: grid;
        grid-template-columns: 40px minmax(0, 1fr);
        gap: 16px;
        padding: 2px var(--rand);
    }
    .msg.mit-kopf {
        margin-top: 16px;
        padding-top: 4px;
    }
    .msg:hover {
        background: rgba(255, 255, 255, 0.025);
    }
    .msg.geloescht .msg-inhalt {
        opacity: 0.6;
    }
    .msg-links {
        display: flex;
        justify-content: center;
    }
    .avatar {
        width: 40px;
        height: 40px;
        border-radius: 50%;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        font-weight: 600;
        font-size: 1.0625rem;
        color: var(--text);
        background: hsl(var(--h) 28% 26%);
    }
    .nebenzeit {
        visibility: hidden;
        font-size: 0.6875rem;
        color: var(--leise);
        line-height: 1.55;
    }
    .msg:hover .nebenzeit {
        visibility: visible;
    }
    .msg-kopf {
        display: flex;
        align-items: baseline;
        gap: 8px;
        flex-wrap: wrap;
    }
    .autor {
        font-weight: 600;
    }
    .bot {
        font-size: 0.6875rem;
        padding: 0 6px;
        border-radius: 4px;
        box-shadow: inset 0 0 0 1px var(--rahmen);
        color: var(--leise);
    }
    .msg-kopf time {
        font-size: 0.75rem;
        color: var(--leise);
    }
    .marke {
        font-size: 0.75rem;
        color: var(--leise);
    }
    .marke.rot {
        color: #ffb4a8;
    }
    .text {
        white-space: pre-wrap;
        overflow-wrap: anywhere;
        line-height: 1.5;
        font-size: 0.9375rem;
    }
    .text :global(a) {
        color: var(--akzent);
        text-decoration: underline;
        text-underline-offset: 3px;
    }
    .text :global(code) {
        font-family: Mono, monospace;
        font-size: 0.85em;
        padding: 1px 6px;
        border-radius: 4px;
        background: var(--fl);
        box-shadow: inset 0 0 0 1px var(--linie);
    }
    .text :global(pre) {
        font-family: Mono, monospace;
        font-size: 0.8125rem;
        margin: 4px 0;
        padding: 8px 12px;
        border-radius: 8px;
        background: var(--fl);
        box-shadow: inset 0 0 0 1px var(--linie);
        overflow-x: auto;
        white-space: pre;
    }

    .embed {
        margin-top: 8px;
        padding: 8px 16px 12px;
        max-width: 560px;
        border-radius: 8px;
        background: var(--fl);
        border-left: 3px solid var(--rahmen);
        font-size: 0.9375rem;
    }
    .e-leise {
        font-size: 0.8125rem;
        color: var(--leise);
    }
    .e-titel {
        font-weight: 600;
        margin: 2px 0;
    }
    .e-titel a {
        color: var(--akzent);
    }
    .e-feld {
        margin-top: 8px;
    }
    .e-feld b {
        font-size: 0.875rem;
    }
    .e-fuss {
        margin-top: 8px;
    }

    .anhang-bild {
        max-width: min(100%, 420px);
        border-radius: 8px;
        margin-top: 8px;
    }
    .anhang {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        min-height: 44px;
        margin-top: 8px;
        padding: 0 16px;
        border-radius: 8px;
        box-shadow: inset 0 0 0 1px var(--linie);
        color: var(--akzent);
        font-size: 0.875rem;
    }
    .anhang:hover {
        box-shadow: inset 0 0 0 1px var(--rahmen);
    }
    .anhang span {
        color: var(--leise);
    }
    .anhang.fehlt {
        color: var(--leise);
    }

    @media (max-width: 860px) {
        .tz-haupt {
            grid-template-columns: minmax(0, 1fr) auto;
            grid-template-areas:
                'titel zeit'
                'bereich status';
            gap: 4px 16px;
        }
        .tz-titel {
            grid-area: titel;
        }
        .tz-zeit {
            grid-area: zeit;
            align-self: start;
            font-size: 0.75rem;
        }
        .tz-bereich {
            grid-area: bereich;
            font-size: 0.875rem;
        }
        .tz-status {
            grid-area: status;
            text-align: right;
            font-size: 0.875rem;
        }
        .tz.alt .tz-haupt {
            grid-template-columns: minmax(0, 1fr) auto;
            grid-template-areas:
                'titel zeit'
                'bereich groesse';
        }
        .tz-groesse {
            grid-area: groesse;
        }
        .tz-pfeil {
            display: none;
        }
    }
    @media (max-width: 560px) {
        .kennzahlen {
            grid-template-columns: repeat(2, minmax(0, 1fr));
            row-gap: 16px;
        }
        .zahl:nth-child(odd) {
            border-left: 0;
            padding-left: 0;
        }
        .zahl .wert {
            font-size: 1.75rem;
        }
        .msg {
            grid-template-columns: 32px minmax(0, 1fr);
            gap: 12px;
        }
        .avatar {
            width: 32px;
            height: 32px;
            font-size: 0.9375rem;
        }
        .nebenzeit {
            display: none;
        }
        .suche .knopf {
            padding-inline: 14px;
        }
    }
    @media (prefers-reduced-motion: reduce) {
    }
</style>
