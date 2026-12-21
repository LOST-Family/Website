<script lang="ts">
    import { onMount, tick } from 'svelte';
    import { user, loading as authLoading, login } from './auth';
    import TicketVerwaltung from './TicketVerwaltung.svelte';
    import Skelett from './Skelett.svelte';
    import { discordIdAus } from './suche';
    import { formatiere } from './formatierung';
    import Tuerschild from './heim/arbeit-tuerschild.svelte';
    import './heim/arbeit.css';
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

<div class="hm-seite ar-flaeche tickets-page">
    {#if $authLoading}
        <section class="hm-kopf ar-kopf">
            <h1 class="hm-titel mittel">Tickets</h1>
            <p class="hm-satz">Was du hier siehst, entspricht deinen Rollen auf Discord.</p>
        </section>
        <!-- Solange die Anmeldung geprüft wird, ist offen, wie viele Server darüber stehen (eine oder zwei Reihen):
             ein Skelett hier würde danach nach unten rutschen. Darum nur der Kopf; das Skelett kommt mit der Serverwahl. -->
        <span class="nur-vorleser" role="status">Tickets werden geladen …</span>
    {:else if !$user}
        <section class="hm-kopf ar-kopf">
            <h1 class="hm-titel mittel">Tickets</h1>
            <p class="hm-satz">Was du hier siehst, entspricht deinen Rollen auf Discord.</p>
        </section>
        <div class="ab">
            <div>
                <p class="ab-text">
                    Das Ticket-Dashboard zeigt dir genau die Bereiche, die du auch in Discord siehst.
                    Dafür musst du angemeldet sein.
                </p>
                <button class="knopf" on:click={login}>Mit Discord anmelden</button>
            </div>
            <Tuerschild />
        </div>
    {:else if $ticketGuilds !== null && $ticketGuilds.length === 0 && verwaltungGeladen && verwaltungGuilds.length === 0}
        <section class="hm-kopf ar-kopf">
            <h1 class="hm-titel mittel">Kein Zugriff</h1>
            <p class="hm-satz">
                Tickets sieht nur, wer in Discord die entsprechende Team-Rolle trägt. Das Dashboard
                fragt den Ticket-Bot, und der prüft deine echten Rollen.
            </p>
        </section>
    {:else}
        {#if !detail && !detailVorschau}
            <section class="hm-kopf ar-kopf">
                <h1 class="hm-titel mittel">Tickets</h1>
                <p class="hm-satz">Was du hier siehst, entspricht deinen Rollen auf Discord.</p>
            </section>
        {/if}

        {#if serverListe.length > 1 && !detail && !detailVorschau}
            <div class="server-wahl" role="group" aria-label="Server">
                {#each serverListe as g (g.id)}
                    <button
                        class="ar-wahl server"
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

        {#if laedt && !verwaltungGeladen}
            <!-- Erst wenn feststeht, welche Server oben stehen (eine oder zwei Reihen), kommt das Skelett –
                 sonst rutschte es nach unten, sobald die Serverwahl erscheint. -->
            <span class="nur-vorleser" role="status">Tickets werden geladen …</span>
        {:else if laedt}
            <!-- Platzhalter in der Form der Übersicht: Kennzahlen, Reiter, Zeilen -->
            <p class="lage" aria-hidden="true">
                Gerade <span class="ar-platz"></span> offen, <span class="ar-platz"></span> davon hat noch niemand übernommen.
                Bisher <span class="ar-platz"></span> geschlossen, <span class="ar-platz"></span> aus Ticket Tool übernommen.
            </p>
            <div class="hm-reiter platzhalter-reiter" aria-hidden="true"><span></span></div>
            <div class="hm-brett liste-brett"><div class="suche-platz"></div><Skelett anzahl={6} rund={false} titel="Tickets werden geladen" /></div>
        {:else if detailVorschau && !detail}
            <!-- Ticket angeklickt, Verlauf kommt noch: Kopf aus der Zeile, Nachrichten als Platzhalter -->
            <div class="verlauf">
                <div class="verlauf-kopf">
                    <button class="textlink zurueck" on:click={detailSchliessen}>
                        <span aria-hidden="true">←</span> Alle Tickets
                    </button>
                    <h2 class="hm-titel mittel">{detailVorschau.channel_name}</h2>
                    <dl>
                        <div><dt>Bereich</dt><dd>{detailVorschau.panel ?? '—'}</dd></div>
                        <div><dt>Eröffner</dt><dd>{detailVorschau.owner_name ?? detailVorschau.owner_id}</dd></div>
                        <div>
                            <dt>Status</dt>
                            <dd><span class="ar-gravur" class:stark={detailVorschau.status === 'open'}>{statusText(detailVorschau.status)}</span></dd>
                        </div>
                        <div><dt>Geöffnet</dt><dd class="ar-zahl">{zeit(detailVorschau.opened_at)}</dd></div>
                    </dl>
                </div>
                <div class="hm-brett"><Skelett anzahl={5} titel="Verlauf wird geladen" /></div>
            </div>
        {:else if detail}
            <!-- Verlauf eines einzelnen Tickets: eigene Ansicht -->
            <div class="verlauf">
                <div class="verlauf-kopf">
                    <button class="textlink zurueck" on:click={detailSchliessen}>
                        <span aria-hidden="true">←</span> Alle Tickets
                    </button>
                    <h2 class="hm-titel mittel">{detail.ticket.channel_name}</h2>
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
                            <dd>
                                <span class="ar-gravur" class:stark={detail.ticket.status === 'open'}>{statusText(detail.ticket.status)}</span>
                            </dd>
                        </div>
                        <div>
                            <dt>Geöffnet</dt>
                            <dd class="ar-zahl">{zeit(detail.ticket.opened_at)}</dd>
                        </div>
                        {#if detail.ticket.closed_at && detail.ticket.closed_at !== 'null'}
                            <div>
                                <dt>Geschlossen</dt>
                                <dd class="ar-zahl">{zeit(detail.ticket.closed_at)}</dd>
                            </div>
                        {/if}
                        <div>
                            <dt>Nachrichten</dt>
                            <dd class="ar-zahl">{detail.messages.length}</dd>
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
                    <p class="hm-leer">
                        Für dieses Ticket wurde kein Verlauf aufgezeichnet. Bei Tickets, die vor der
                        Umstellung geschlossen wurden, ist das normal — deren Verlauf liegt weiterhin
                        als Ticket-Tool-Transcript im Log-Kanal.
                    </p>
                {/if}

                <div class="hm-brett nachrichten">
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
                                        style:--h={farbton(m.author_id, m.author_name)}
                                        aria-hidden="true">{initiale(m.author_name)}</span
                                    >
                                {:else}
                                    <time class="ar-zahl nebenzeit">{uhr(m.sent_at)}</time>
                                {/if}
                            </div>
                            <div class="msg-inhalt">
                                {#if z.kopf}
                                    <div class="msg-kopf">
                                        <span class="autor">{m.author_name}</span>
                                        {#if m.bot}<span class="bot">Bot</span>{/if}
                                        <time class="ar-zahl">{uhr(m.sent_at)}</time>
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
                                            <span class="ar-zahl">{groesse(a.size)}</span>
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
            {#if stats?.visible}
                <!-- Kennzahlen als Satz wie auf der Startseite („16 Clans …“): Zahl fett, Wort daneben -->
                <p class="lage">
                    Gerade <b>{stats.open}</b> offen, <b>{stats.unclaimed}</b> davon hat noch niemand übernommen.
                    Bisher <b>{stats.closed}</b> geschlossen, <b>{stats.legacy}</b> aus Ticket Tool übernommen.
                </p>
            {/if}

            <div class="hm-reiter" role="tablist" aria-label="Ansicht">
                {#if !nurVerwaltung}
                    <button role="tab" aria-selected={reiter === 'offen'} class:aktiv={reiter === 'offen'} on:click={() => reiterWechseln('offen')}>Offen</button>
                    <button role="tab" aria-selected={reiter === 'alle'} class:aktiv={reiter === 'alle'} on:click={() => reiterWechseln('alle')}>Alle</button>
                    <button role="tab" aria-selected={reiter === 'altdaten'} class:aktiv={reiter === 'altdaten'} on:click={() => reiterWechseln('altdaten')}>Aus Ticket Tool</button>
                {/if}
                {#if darfVerwalten}
                    <button role="tab" aria-selected={reiter === 'verwaltung'} class:aktiv={reiter === 'verwaltung'} on:click={() => reiterWechseln('verwaltung')}>Verwaltung</button>
                {/if}
            </div>

            <div class="bereich" class:hm-brett={reiter !== 'verwaltung'} class:liste-brett={reiter !== 'verwaltung'}>
                {#if reiter === 'verwaltung' && guild}
                    <TicketVerwaltung {apiBaseUrl} guildId={guild.id} {theme} />
                {:else if reiter === 'altdaten'}
                    <p class="hm-leer kurz">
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
                                        <span class="tz-zeit ar-zahl">{zeit(z.closed_at)}</span>
                                        <span class="tz-groesse ar-zahl">{groesse(z.size)}</span>
                                        <span class="tz-pfeil" aria-hidden="true">↗</span>
                                    </a>
                                </li>
                            {/each}
                        </ul>
                    {:else if listeLaedt}
                        <Skelett anzahl={5} rund={false} titel="Transcripts werden geladen" />
                    {:else}
                        <p class="hm-leer">Für diesen Server liegen keine Transcripts aus Ticket Tool vor.</p>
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
                                                        <strong class="niemand">niemand zuständig</strong>
                                                    {/if}
                                                {/if}
                                            </span>
                                        </span>
                                        <span class="tz-bereich">{z.panel ?? '—'}</span>
                                        <span class="tz-status"><span class="ar-gravur" class:stark={z.status === 'open'}>{statusText(z.status)}</span></span>
                                        <span class="tz-zeit ar-zahl">{zeit(z.opened_at)}</span>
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
                            <p class="hm-leer">Kein Ticket passt zu „{suche}“. Gesucht wird im Kanalnamen (auch Teile, etwa die Nummer) und nach der Discord-ID des Eröffners.</p>
                            <button class="knopf zweit klein" on:click={sucheLeeren}>Suche zurücksetzen</button>
                        </div>
                    {:else if reiter === 'offen'}
                        <div class="leer">
                            <p class="hm-leer">Gerade ist kein Ticket offen. Geschlossene findest du unter „Alle“.</p>
                            <button class="knopf zweit klein" on:click={() => reiterWechseln('alle')}>Alle Tickets zeigen</button>
                        </div>
                    {:else}
                        <p class="hm-leer">Hier wurde noch kein Ticket eröffnet. Sobald jemand auf Discord eins aufmacht, steht es hier.</p>
                    {/if}
                {/if}

                {#if reiter !== 'verwaltung' && seitenZahl > 1}
                    <div class="blaettern">
                        <button class="knopf zweit klein" disabled={aktuelleSeite === 0} on:click={() => blaettern(-1)}>← Zurück</button>
                        <span class="ar-zahl">Seite {aktuelleSeite + 1} von {seitenZahl}</span>
                        <button class="knopf zweit klein" disabled={aktuelleSeite + 1 >= seitenZahl} on:click={() => blaettern(1)}>Weiter →</button>
                    </div>
                {/if}
            </div>

            {#if reiter !== 'verwaltung' && reiter !== 'altdaten'}
                <div class="auswertung">
                {#if panels.length > 0}
                    <section class="hm-brett">
                        <div class="ar-brett-kopf"><h2 class="hm-zwischen">Bereiche</h2><span>offen von gesamt</span></div>
                        <ul class="hm-liste">
                            {#each panels as p (p.id)}
                                <li class="panelzeile" class:still={!p.active}>
                                    <span class="panel-name">{p.name}{#if !p.active}<span class="leise">, stillgelegt</span>{/if}</span>
                                    <span class="ar-zahl panel-zahl"><b class:null={p.open === 0}>{p.open}</b> von {p.total}</span>
                                </li>
                            {/each}
                        </ul>
                    </section>
                {/if}

                {#if stats?.visible && (stats.per_day ?? []).length > 0}
                    <section class="hm-brett">
                        <div class="ar-brett-kopf"><h2 class="hm-zwischen">Eröffnet in den letzten 30 Tagen</h2></div>
                        <div class="kurve" role="img" aria-label="Neue Tickets je Tag, höchstens {spitze} an einem Tag">
                            {#each stats.per_day ?? [] as tag (tag.day)}
                                <div class="balken" title="{tag.day}: {tag.count}">
                                    <div class="fuellung" style:height="{(tag.count / spitze) * 100}%"></div>
                                    <span class="tag ar-zahl">{datum(tag.day)}</span>
                                </div>
                            {/each}
                        </div>
                    </section>
                {/if}
                </div>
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
        padding: 16px 0;
    }
    .leer .hm-leer {
        padding-bottom: 8px;
    }
    .tickets-page {
        min-height: 60vh;
    }
    .fehlerzeile {
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 12px;
        margin: 0 0 16px;
    }
    .ab {
        display: grid;
        grid-template-columns: minmax(0, 1fr) auto;
        align-items: center;
        gap: 40px 64px;
        padding-top: 8px;
    }
    .ab-text {
        color: #e0d5c0;
        max-width: 52ch;
        margin-bottom: 24px;
        text-wrap: pretty;
    }
    @media (max-width: 860px) {
        .ab {
            grid-template-columns: minmax(0, 1fr);
        }
        .ab > :global(:last-child) {
            justify-self: center;
        }
    }

    /* --- Serverwahl: Messingrahmen + Haken (.ar-wahl) ---------------- */
    .server-wahl {
        display: flex;
        gap: 8px;
        flex-wrap: wrap;
        margin-bottom: 16px;
    }
    .server img {
        width: 22px;
        height: 22px;
        border-radius: 50%;
    }

    /* --- Lage als Satz (statt vier Kennzahl-Kacheln) ------------------ */
    .lage {
        color: #e0d5c0;
        font-size: var(--h-m);
        max-width: 70ch;
        margin-bottom: 16px;
        text-wrap: pretty;
        /* Platz für die Zeilen reservieren, die der Satz echt braucht: Platzhalter und Satz brechen gleich um */
        min-height: 3em;
    }
    .lage b {
        color: var(--text);
        font-weight: 700;
        font-variant-numeric: tabular-nums;
    }
    .platzhalter-reiter {
        height: 49px;
    }

    /* --- Liste auf dem Brett ---------------------------------------- */
    .hm-reiter {
        margin-bottom: 24px;
    }
    .suche-platz {
        height: 74px;
    }
    .suche {
        display: flex;
        align-items: flex-end;
        gap: 16px;
        margin-bottom: 8px;
    }
    .suche .feld {
        flex: 1;
        min-width: 0;
        padding: 0;
        border: 0;
    }
    .suche .etikett {
        display: block;
        color: var(--leise);
        font-size: var(--h-s);
        margin-bottom: 4px;
    }
    .suche input {
        width: 100%;
        min-height: 44px;
        padding: 6px 12px;
        border-radius: var(--radius);
        background: var(--messing-grund);
        box-shadow: inset 0 0 0 1px rgb(242 233 216 / 0.2);
        color: var(--text);
        font: inherit;
        font-size: var(--h-s);
        outline: none;
    }
    .suche input:focus-visible {
        box-shadow: inset 0 0 0 2px var(--akzent);
    }
    .kurz {
        padding: 0 0 16px;
        max-width: 76ch;
    }

    /* --- Ticketliste wie ein Posteingang ----------------------------- */
    .liste {
        border-top: 1px solid var(--linie);
        margin-top: 16px;
    }
    .tz {
        display: grid;
        grid-template-columns: minmax(0, 1fr) 44px;
        align-items: center;
        border-bottom: 1px solid var(--linie);
    }
    .tz:last-child {
        border-bottom: 0;
    }
    .tz.alt {
        grid-template-columns: minmax(0, 1fr);
    }
    .tz-haupt {
        display: grid;
        grid-template-columns: minmax(0, 1fr) 170px 120px 150px;
        gap: 16px;
        align-items: center;
        min-height: 64px;
        padding: 10px 8px;
        margin: 0 -8px 0 -8px;
        text-align: left;
        border-radius: var(--radius);
        font-size: var(--h-s);
    }
    .tz.alt .tz-haupt {
        grid-template-columns: minmax(0, 1fr) 170px 150px 80px 20px;
    }
    .tz-haupt:hover {
        background: rgb(242 233 216 / 0.04);
    }
    .tz-titel {
        display: flex;
        flex-direction: column;
        min-width: 0;
        font-weight: 700;
    }
    .tz.alt .tz-titel {
        overflow-wrap: anywhere;
    }
    .tz-titel b {
        font-size: var(--h-m);
        font-weight: 700;
        line-height: 1.3;
        overflow-wrap: anywhere;
    }
    .tz-sub {
        font-weight: 400;
        color: var(--leise);
    }
    .tz-sub .niemand {
        color: #e0d5c0;
        font-size: var(--h-s);
        font-weight: 700;
    }
    .tz-bereich,
    .tz-groesse {
        color: #d8ccb6;
        overflow-wrap: anywhere;
    }
    .tz-zeit {
        color: var(--leise);
        text-align: right;
        white-space: nowrap;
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
        color: var(--akzent);
        font-weight: 700;
    }
    .tz-dc:hover {
        color: var(--akzent-hell);
    }

    .blaettern {
        display: flex;
        align-items: center;
        justify-content: center;
        gap: 16px;
        margin-top: 24px;
        color: var(--leise);
        font-size: var(--h-s);
    }
    .blaettern .knopf:disabled {
        opacity: 0.35;
        pointer-events: none;
    }

    /* --- Auswertung unter der Liste: zwei Bretter nebeneinander ------ */
    .auswertung {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, 440px), 1fr));
        gap: 24px;
        align-items: start;
        margin-top: 24px;
    }
    .panelzeile {
        display: flex;
        justify-content: space-between;
        gap: 16px;
        align-items: center;
        min-height: 44px;
        padding: 6px 0;
        font-size: var(--h-s);
    }
    .panelzeile:last-child {
        border-bottom: 0;
    }
    .panelzeile.still .panel-name {
        color: var(--leise);
    }
    .panel-name {
        font-weight: 700;
    }
    .panel-zahl {
        color: var(--leise);
        white-space: nowrap;
    }
    .panel-zahl b {
        color: var(--text);
        font-weight: 700;
    }
    .panel-zahl b.null {
        color: var(--leise);
        font-weight: 400;
    }

    .kurve {
        display: flex;
        align-items: flex-end;
        gap: 3px;
        height: 160px;
        padding-bottom: 28px;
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
    /* Daten in hellem Holz, nicht antippbar: kein Messing */
    .fuellung {
        width: 100%;
        background: #cdbfa6;
        opacity: 0.55;
        border-radius: 2px 2px 0 0;
        min-height: 2px;
    }
    .balken .tag {
        position: absolute;
        bottom: -28px;
        left: 0;
        font-size: var(--h-s);
        color: var(--leise);
        white-space: nowrap;
    }
    /* Bei 30 Balken überlappen die Beschriftungen — nur jede siebte zeigen. */
    .balken:not(:nth-child(7n + 1)) .tag {
        display: none;
    }

    /* --- Verlauf ----------------------------------------------------- */
    .verlauf-kopf {
        padding: 24px 0 24px;
    }
    .zurueck {
        margin-left: -8px;
        padding: 0 8px;
    }
    .verlauf-kopf h2 {
        margin: 8px 0 24px;
        overflow-wrap: anywhere;
    }
    .verlauf-kopf dl {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
        gap: 16px 24px;
        margin-bottom: 8px;
        font-size: var(--h-s);
    }
    .verlauf-kopf dt {
        color: var(--leise);
    }
    .verlauf-kopf dd {
        margin: 2px 0 0;
        font-weight: 700;
    }

    .nachrichten {
        padding: 8px 0 24px;
        max-width: 960px;
    }
    .tageszeile {
        display: flex;
        align-items: center;
        gap: 16px;
        margin: 24px 24px 8px;
        color: var(--leise);
        font-size: var(--h-s);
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
        padding: 2px 24px;
    }
    .msg.mit-kopf {
        margin-top: 16px;
        padding-top: 4px;
    }
    .msg:hover {
        background: rgb(242 233 216 / 0.03);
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
        font-weight: 700;
        font-size: var(--h-s);
        color: var(--text);
        /* ruhig, aber je Autor unterscheidbar; Sättigung niedrig, damit es im Holz kein Regenbogen wird */
        background: hsl(var(--h) 20% 27%);
    }
    .nebenzeit {
        visibility: hidden;
        font-size: var(--h-s);
        color: var(--leise);
        line-height: 1.5;
    }
    .msg:hover .nebenzeit {
        visibility: visible;
    }
    .msg-kopf {
        display: flex;
        align-items: baseline;
        gap: 8px;
        flex-wrap: wrap;
        font-size: var(--h-s);
    }
    .autor {
        font-weight: 700;
    }
    .bot {
        padding: 0 6px;
        border-radius: 4px;
        background: var(--messing-grund);
        box-shadow: inset 0 0 0 1px rgb(242 233 216 / 0.14);
        color: #d8ccb6;
    }
    .msg-kopf time,
    .marke {
        color: var(--leise);
    }
    .marke.rot {
        color: #f0b3a3;
    }
    .text {
        white-space: pre-wrap;
        overflow-wrap: anywhere;
        line-height: 1.5;
        font-size: var(--h-s);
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
        background: var(--messing-grund);
        box-shadow: inset 0 0 0 1px var(--linie);
    }
    .text :global(pre) {
        font-family: Mono, monospace;
        font-size: 0.8125rem;
        margin: 4px 0;
        padding: 8px 12px;
        border-radius: 4px;
        background: var(--messing-grund);
        box-shadow: inset 0 0 0 1px var(--linie);
        overflow-x: auto;
        white-space: pre;
    }

    /* Discord-Embed im Verlauf: die Leiste links ist Discords eigene Kennzeichnung, hier neutral */
    .embed {
        margin-top: 8px;
        padding: 8px 16px 12px;
        max-width: 560px;
        border-radius: 4px;
        background: var(--messing-grund);
        border-left: 3px solid var(--rahmen);
        font-size: var(--h-s);
    }
    .e-leise {
        color: var(--leise);
    }
    .e-titel {
        font-weight: 700;
        margin: 2px 0;
    }
    .e-titel a {
        color: var(--akzent);
    }
    .e-feld {
        margin-top: 8px;
    }
    .e-fuss {
        margin-top: 8px;
    }

    .anhang-bild {
        max-width: min(100%, 420px);
        border-radius: 4px;
        margin-top: 8px;
    }
    .anhang {
        display: inline-flex;
        align-items: center;
        gap: 8px;
        min-height: 44px;
        margin-top: 8px;
        padding: 0 16px;
        border-radius: 4px;
        background: var(--messing-grund);
        box-shadow: inset 0 0 0 1px rgb(226 181 88 / 0.45);
        color: var(--akzent);
        font-size: var(--h-s);
        font-weight: 700;
    }
    .anhang:hover {
        box-shadow: inset 0 0 0 1px var(--akzent);
    }
    .anhang span {
        color: var(--leise);
        font-weight: 400;
    }
    .anhang.fehlt {
        color: var(--leise);
        box-shadow: inset 0 0 0 1px var(--linie);
        font-weight: 400;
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
        }
        .tz-bereich {
            grid-area: bereich;
        }
        .tz-status {
            grid-area: status;
            text-align: right;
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
        .lage {
            min-height: 4.5em;
        }
    }
    @media (max-width: 560px) {
        .msg {
            grid-template-columns: 32px minmax(0, 1fr);
            gap: 12px;
            padding: 2px 4px;
        }
        .tageszeile {
            margin-inline: 4px;
        }
        .avatar {
            width: 32px;
            height: 32px;
        }
        .nebenzeit {
            display: none;
        }
        .suche .knopf {
            padding-inline: 14px;
        }
        /* zwei Zeilen: Titel + Zustand, darunter Bereich + Zeit */
        .tz-haupt {
            grid-template-areas:
                'titel status'
                'bereich zeit';
            gap: 4px 12px;
        }
        .tz-status {
            align-self: start;
        }
        .tz-zeit {
            align-self: center;
        }
    }
</style>
