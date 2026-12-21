<script lang="ts">
    import Skelett from './Skelett.svelte';
    import { onMount } from 'svelte';
    import { user, loading as authLoading } from './auth';
    import './heim/arbeit.css';

    export let theme: 'dark' | 'light' = 'dark';
    export let apiBaseUrl: string = '';

    interface ServiceStatus {
        status: string;
        latency: number;
        uptime_minutes: number;
    }

    let statusData: {
        upstream_coc: ServiceStatus;
        upstream_cr: ServiceStatus;
        supercell_coc: ServiceStatus;
        supercell_cr: ServiceStatus;
        website: ServiceStatus;
    } | null = null;
    let latencyHistory: { api: string; latency: number; timestamp: number }[] =
        [];
    let loading = false;
    let error: string | null = null;

    async function fetchData() {
        if (loading) return;
        loading = true;
        error = null;
        try {
            const [statusRes, latencyRes] = await Promise.all([
                fetch(`${apiBaseUrl}/api/admin/status`, {
                    credentials: 'include',
                }),
                fetch(`${apiBaseUrl}/api/admin/latency`, {
                    credentials: 'include',
                }),
            ]);

            if (statusRes.ok) {
                statusData = await statusRes.json();
            } else if (statusRes.status === 403) {
                error =
                    'Zugriff verweigert: Administrator-Rechte erforderlich.';
            } else {
                error = `Fehler beim Abrufen des Status (HTTP ${statusRes.status})`;
            }

            if (latencyRes.ok) {
                latencyHistory = await latencyRes.json();
            }
        } catch (e) {
            console.error('Failed to fetch data:', e);
            error =
                'Netzwerkfehler beim Abrufen der Daten. Ist das Backend erreichbar?';
        } finally {
            loading = false;
        }
    }

    onMount(() => {
        if (!$authLoading && $user?.is_admin) {
            fetchData();
        }
    });

    $: if (!$authLoading && $user?.is_admin && !statusData && !error && !loading) {
        fetchData();
    }

    $: if (!$authLoading && !$user?.is_admin) {
        error = 'Administrator-Zutritt verweigert.';
    }

    function getStatusColor(status: string | undefined) {
        if (status === 'ONLINE') return 'text-green-500';
        if (status === 'OFFLINE') return 'text-red-500';
        return 'text-gray-500';
    }

    $: upstreamCocData = latencyHistory.filter(
        (d) => d.api === 'upstream_coc' && d.latency !== -1
    );
    $: upstreamCrData = latencyHistory.filter(
        (d) => d.api === 'upstream_cr' && d.latency !== -1
    );
    $: supercellCocData = latencyHistory.filter(
        (d) => d.api === 'supercell_coc' && d.latency !== -1
    );
    $: supercellCrData = latencyHistory.filter(
        (d) => d.api === 'supercell_cr' && d.latency !== -1
    );
    $: websiteData = latencyHistory.filter(
        (d) => d.api === 'website' && d.latency !== -1
    );

    let hoveredPoint: {
        api: string;
        latency: number;
        timestamp: number;
    } | null = null;
    let hoverX = 0;
    let hoverY = 0;

    const SVG_WIDTH = 400;
    const SVG_HEIGHT = 100;

    function handleMouseMove(
        e: MouseEvent,
        data: { latency: number; timestamp: number; api: string }[],
        api: string
    ) {
        if (!data.length) return;

        const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
        const x = e.clientX - rect.left;
        const width = rect.width;

        const minTime = Math.min(...data.map((d) => d.timestamp));
        const maxTime = Math.max(...data.map((d) => d.timestamp));
        const timeRange = maxTime - minTime || 1;

        const hoveredTimestamp = minTime + (x / width) * timeRange;

        // Find closest point
        const closest = data.reduce((prev, curr) => {
            return Math.abs(curr.timestamp - hoveredTimestamp) <
                Math.abs(prev.timestamp - hoveredTimestamp)
                ? curr
                : prev;
        });

        hoveredPoint = closest;
        // Use SVG coordinates for internal SVG elements (line/circle)
        hoverX = ((closest.timestamp - minTime) / timeRange) * SVG_WIDTH;

        const maxLatency = Math.max(...data.map((d) => d.latency), 100);
        // Use percentage (0-100) for tooltip positioning
        hoverY = (1 - closest.latency / maxLatency) * 100;
    }

    function formatTime(timestamp: number) {
        return new Date(timestamp * 1000).toLocaleTimeString([], {
            hour: '2-digit',
            minute: '2-digit',
        });
    }

    function formatDuration(minutes: number) {
        if (minutes < 60) return `${minutes} min`;
        const h = Math.floor(minutes / 60);
        const m = minutes % 60;
        if (m === 0) return `${h} h`;
        return `${h} h ${m} min`;
    }

    function generatePath(
        data: { latency: number; timestamp: number }[],
        width: number,
        height: number
    ) {
        if (data.length < 2) return '';

        const minTime = Math.min(...data.map((d) => d.timestamp));
        const maxTime = Math.max(...data.map((d) => d.timestamp));
        const timeRange = maxTime - minTime || 1;

        const maxLatency = Math.max(...data.map((d) => d.latency), 100);

        return data
            .map((d, i) => {
                const x = ((d.timestamp - minTime) / timeRange) * width;
                const y = height - (d.latency / maxLatency) * height;
                return `${i === 0 ? 'M' : 'L'} ${x} ${y}`;
            })
            .join(' ');
    }

    $: dienste = statusData
        ? [
              { name: 'Website', s: statusData.website },
              { name: 'CoC Upstream API', s: statusData.upstream_coc },
              { name: 'CoC Supercell API', s: statusData.supercell_coc },
              { name: 'CR Upstream API', s: statusData.upstream_cr },
              { name: 'CR Supercell API', s: statusData.supercell_cr },
          ]
        : [];

    $: diagramme = [
        {
            gruppe: 'Clash of Clans',
            items: [
                { api: 'upstream_coc', name: 'CoC Upstream API', daten: upstreamCocData },
                { api: 'supercell_coc', name: 'CoC Supercell API', daten: supercellCocData },
            ],
        },
        {
            gruppe: 'Clash Royale',
            items: [
                { api: 'upstream_cr', name: 'CR Upstream API', daten: upstreamCrData },
                { api: 'supercell_cr', name: 'CR Supercell API', daten: supercellCrData },
            ],
        },
        {
            gruppe: 'Website',
            items: [{ api: 'website', name: 'Website', daten: websiteData }],
        },
    ];

    $: online = dienste.filter((d) => d.s.status === 'ONLINE').length;

    function mittel(d: { latency: number }[]) {
        return d.length > 0
            ? Math.round(d.reduce((a, b) => a + b.latency, 0) / d.length)
            : 0;
    }
</script>

<div class="hm-seite ar-flaeche">
<section class="hm-kopf ar-kopf">
    <h1 class="hm-titel mittel">Admin</h1>
    <p class="hm-satz">
        {#if statusData}
            {#if online === dienste.length}Alle <b>{dienste.length}</b> Schnittstellen sind erreichbar.{:else}<b>{dienste.length - online}</b> von <b>{dienste.length}</b> Schnittstellen antworten nicht.{/if}
            Die Website antwortet in <b>{statusData.website.latency} ms</b>.
        {:else if !error}
            <span class="ar-platz"></span> Schnittstellen werden geprüft. Die Website antwortet in <span class="ar-platz"></span> ms.
        {:else}
            Erreichbarkeit und Antwortzeiten der Schnittstellen.
        {/if}
    </p>
</section>

{#if error}
    <section class="hm-brett">
        {#if error.includes('Zutritt verweigert')}
            <h2 class="hm-zwischen">Zutritt verweigert</h2>
            <p class="hm-leer sperr-text">
                Du benötigst Administrator-Rechte, um auf diese Seite zuzugreifen.
            </p>
            <div class="aktionen">
                <button class="knopf" on:click={() => (window.location.href = '/')}>
                    Zur Startseite
                </button>
                <button class="knopf zweit" on:click={() => window.history.back()}>
                    Zurück
                </button>
            </div>
        {:else}
            <p class="fehler" role="alert">{error}</p>
            {#if $user?.is_admin}
                <button class="knopf" on:click={fetchData}>Erneut versuchen</button>
            {/if}
        {/if}
    </section>
{:else if (loading && !statusData) || $authLoading}
    <section class="hm-brett">
        <div class="ar-brett-kopf"><h2 class="hm-zwischen">Dienste</h2></div>
        <Skelett anzahl={5} rund={false} titel="Status wird geladen" />
    </section>
{:else if statusData}
    <section class="hm-brett">
        <div class="ar-brett-kopf">
            <h2 class="hm-zwischen">Dienste</h2>
            <!-- Aktualisieren lässt die Tabelle stehen und zeigt die Arbeit am Knopf (vorher wich alles dem Ladetext) -->
            <button class="knopf zweit klein" class:arbeitet={loading} aria-busy={loading} on:click={fetchData}>Aktualisieren</button>
        </div>
        <table class="dienste">
            <thead>
                <tr>
                    <th>Dienst</th>
                    <th>Status</th>
                    <th class="zahl">Läuft seit</th>
                    <th class="zahl">Antwort</th>
                </tr>
            </thead>
            <tbody>
                {#each dienste as d}
                    <tr>
                        <td class="dname">{d.name}</td>
                        <td>
                            <span class="ar-gravur" class:warn={d.s.status !== 'ONLINE'}>
                                {d.s.status === 'ONLINE' ? 'online' : d.s.status === 'OFFLINE' ? 'offline' : d.s.status}
                            </span>
                        </td>
                        <td class="zahl ar-zahl">{formatDuration(d.s.uptime_minutes)}</td>
                        <td class="zahl ar-zahl">{d.s.latency} ms</td>
                    </tr>
                {/each}
            </tbody>
        </table>
    </section>

    <section class="hm-brett">
        <div class="ar-brett-kopf">
            <h2 class="hm-zwischen">Antwortzeiten der letzten 24 Stunden</h2>
        </div>

        {#each diagramme as g}
            <h3 class="gruppe">{g.gruppe}</h3>
            <div class="diagramme">
                {#each g.items as c}
                    <div class="diagramm">
                        <div class="dk">
                            <span class="dtitel">{c.name}</span>
                            <span class="ar-zahl leise">im Mittel {mittel(c.daten)} ms</span>
                        </div>
                        <div
                            class="svg-container"
                            on:mouseleave={() => (hoveredPoint = null)}
                            role="presentation"
                        >
                            {#if c.daten.length > 1}
                                <svg
                                    viewBox="0 0 400 100"
                                    preserveAspectRatio="none"
                                    on:mousemove={(e) => handleMouseMove(e, c.daten, c.api)}
                                    role="img"
                                    aria-label="Antwortzeiten {c.name}, im Mittel {mittel(c.daten)} ms"
                                >
                                    <path
                                        d={generatePath(c.daten, 400, 100)}
                                        fill="none"
                                        class="linie"
                                        stroke-width="1.5"
                                        vector-effect="non-scaling-stroke"
                                    />
                                    {#if hoveredPoint && hoveredPoint.api === c.api}
                                        <line
                                            x1={hoverX}
                                            y1="0"
                                            x2={hoverX}
                                            y2="100"
                                            class="lot"
                                            stroke-width="1"
                                            vector-effect="non-scaling-stroke"
                                        />
                                    {/if}
                                </svg>
                                {#if hoveredPoint && hoveredPoint.api === c.api}
                                    <div
                                        class="punkt"
                                        style:left="{(hoverX / SVG_WIDTH) * 100}%"
                                        style:top="{hoverY}%"
                                    ></div>
                                    <div
                                        class="tooltip"
                                        style:left="{(hoverX / SVG_WIDTH) * 100}%"
                                        style:top="{hoverY}%"
                                    >
                                        <span class="ar-zahl leise">{formatTime(hoveredPoint.timestamp)}</span>
                                        <span class="ar-zahl">{hoveredPoint.latency} ms</span>
                                    </div>
                                {/if}
                            {:else}
                                <p class="hm-leer leer">Noch keine Messwerte. Sie kommen alle paar Minuten dazu.</p>
                            {/if}
                        </div>
                    </div>
                {/each}
            </div>
        {/each}
    </section>
{/if}
</div>

<style>
    .sperr-text { margin: 12px 0 24px; }
    .aktionen { display: flex; flex-wrap: wrap; gap: 12px; }
    .dienste { width: 100%; border-collapse: collapse; font-size: var(--h-s); }
    .dienste th {
        text-align: left; font-weight: 400; color: var(--leise);
        padding: 8px 16px 8px 0; border-bottom: 1px solid var(--linie);
    }
    .dienste td { padding: 0 16px 0 0; height: 52px; border-bottom: 1px solid var(--linie); }
    .dienste .zahl { text-align: right; white-space: nowrap; padding-right: 0; }
    .dienste th.zahl { padding-left: 16px; }
    .dname { font-weight: 700; }
    .gruppe {
        font-size: var(--h-s);
        font-weight: 700;
        margin: 32px 0 12px;
    }
    .gruppe:first-of-type { margin-top: 0; }
    .diagramme {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr));
        gap: 24px 48px;
        border-top: 1px solid var(--linie);
        padding-top: 16px;
    }
    .dk {
        display: flex;
        justify-content: space-between;
        align-items: baseline;
        gap: 12px;
        margin-bottom: 8px;
        font-size: var(--h-s);
    }
    .dtitel { color: #e0d5c0; }
    .svg-container {
        position: relative;
        height: 110px;
        border-bottom: 1px solid var(--linie);
    }
    .svg-container svg { width: 100%; height: 100%; display: block; touch-action: pan-y; }
    /* Messkurve in hellem Holz (Daten, nicht antippbar: kein Messing, kein Eisblau mehr) */
    .linie { stroke: #cdbfa6; }
    .lot { stroke: rgb(242 233 216 / 0.25); }
    .leer { display: flex; align-items: center; height: 100%; font-size: var(--h-s); }
    .punkt {
        position: absolute;
        width: 8px;
        height: 8px;
        margin: -4px 0 0 -4px;
        border-radius: 50%;
        background: var(--text);
        pointer-events: none;
    }
    .tooltip {
        position: absolute;
        transform: translate(-50%, -150%);
        display: flex;
        gap: 8px;
        padding: 4px 10px;
        background: var(--messing-grund);
        border-radius: 4px;
        box-shadow: inset 0 0 0 1px var(--rahmen), 0 8px 16px rgb(10 7 4 / 0.4);
        font-size: var(--h-s);
        pointer-events: none;
        white-space: nowrap;
        z-index: 2;
    }
    @media (max-width: 640px) {
        .dienste th, .dienste td { padding-right: 8px; }
        .dienste .ar-gravur { padding: 0 6px; }
    }
</style>
