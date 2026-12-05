import { Component, inject, OnInit, signal } from '@angular/core';
import { CommonModule } from '@angular/common';
import { DomSanitizer, SafeHtml } from '@angular/platform-browser';
import { HttpClient } from '@angular/common/http';
import { ActivatedRoute, Router, RouterLink } from '@angular/router';
import {
  LucideAngularModule,
  Flame,
  Home,
  ShieldCheck,
  Database,
  HardDrive,
  Zap,
  Settings,
  Download,
  Copy,
  Check,
  ArrowLeft,
  Eye,
  EyeOff,
  ChevronRight,
} from 'lucide-angular';
import { AuthPanelComponent } from './auth-panel.component';

interface AppRecord {
  id: string;
  name: string;
  project_id: string;
  api_key: string;
  created_at: string;
}

interface AppSecrets {
  apiKey: string;
  authDomain: string;
  projectId: string;
  storageBucket: string;
  appId: string;
  flamebaze: {
    appName: string;
    consoleUrl: string;
    authUrl: string;
    flamestoreUrl: string;
    storageUrl: string;
    functionsUrl: string;
  };
}

type SectionKey = 'overview' | 'auth' | 'flamestore' | 'storage' | 'functions' | 'settings';

@Component({
  selector: 'app-workspace',
  standalone: true,
  imports: [CommonModule, RouterLink, LucideAngularModule, AuthPanelComponent],
  template: `
    <div class="flex h-screen w-full overflow-hidden bg-slate-950 text-slate-50">
      <!-- Firebase-like Left Sidebar -->
      <aside class="w-64 shrink-0 h-full overflow-y-auto bg-slate-950 border-r border-slate-800/80 flex flex-col">
        <div class="h-14 px-5 border-b border-slate-800/80 flex items-center justify-between">
          <a routerLink="/" class="flex items-center gap-2.5 text-slate-100 hover:text-white font-semibold text-sm">
            <div class="w-7 h-7 rounded-lg bg-gradient-to-br from-orange-500/25 to-amber-500/10 border border-orange-500/30 flex items-center justify-center">
              <lucide-icon [img]="Flame" class="text-orange-400" [size]="16" aria-hidden="true"></lucide-icon>
            </div>
            <span class="tracking-tight">Flamebaze</span>
          </a>
          <a
            routerLink="/"
            class="inline-flex items-center gap-1 text-xs text-slate-400 hover:text-sky-400 transition-colors"
          >
            <lucide-icon [img]="ArrowLeft" [size]="12" aria-hidden="true"></lucide-icon>
            <span>Apps</span>
          </a>
        </div>

        @if (app(); as currentApp) {
          <div class="px-4 py-3.5 border-b border-slate-800/80">
            <div class="flex items-center gap-2.5">
              <div class="w-8 h-8 rounded-lg bg-gradient-to-br from-sky-500/20 to-indigo-500/20 border border-sky-500/25 flex items-center justify-center text-xs font-bold text-sky-300 uppercase shrink-0">
                {{ currentApp.name.slice(0, 1) }}
              </div>
              <div class="min-w-0">
                <div class="text-sm font-semibold text-slate-100 truncate">{{ currentApp.name }}</div>
                <div class="text-[11px] font-mono text-slate-400 truncate">{{ currentApp.project_id }}</div>
              </div>
            </div>
          </div>
        }

        <nav class="flex-1 p-3 space-y-1">
          <button
            (click)="selectSection('overview')"
            [class]="navClass('overview')"
          >
            <lucide-icon [img]="Home" [size]="16" aria-hidden="true"></lucide-icon>
            <span>Project Overview</span>
          </button>

          <div class="pt-4 pb-1 px-3 text-[11px] font-semibold uppercase tracking-wider text-slate-500">
            Build
          </div>

          <button (click)="selectSection('auth')" [class]="navClass('auth')">
            <lucide-icon [img]="ShieldCheck" [size]="16" aria-hidden="true"></lucide-icon>
            <span>Authentication</span>
          </button>
          <button (click)="selectSection('flamestore')" [class]="navClass('flamestore')">
            <lucide-icon [img]="Database" [size]="16" aria-hidden="true"></lucide-icon>
            <span>Flamestore</span>
          </button>
          <button (click)="selectSection('storage')" [class]="navClass('storage')">
            <lucide-icon [img]="HardDrive" [size]="16" aria-hidden="true"></lucide-icon>
            <span>Storage</span>
          </button>
          <button (click)="selectSection('functions')" [class]="navClass('functions')">
            <lucide-icon [img]="Zap" [size]="16" aria-hidden="true"></lucide-icon>
            <span>Functions</span>
          </button>

          <div class="pt-4 pb-1 px-3 text-[11px] font-semibold uppercase tracking-wider text-slate-500">
            Configure
          </div>

          <button (click)="selectSection('settings')" [class]="navClass('settings')">
            <lucide-icon [img]="Settings" [size]="16" aria-hidden="true"></lucide-icon>
            <span>Project Settings</span>
          </button>
        </nav>
      </aside>

      <!-- Main Workspace -->
      <div class="flex-1 flex flex-col min-w-0 h-full overflow-y-auto scroll-smooth">
        <header class="sticky top-0 z-20 shrink-0 h-14 px-8 bg-slate-950/80 backdrop-blur-md border-b border-slate-800/80 flex items-center justify-between gap-4">
          <div class="flex items-center gap-2 text-sm min-w-0">
            <a routerLink="/" class="text-slate-500 hover:text-slate-300 transition-colors hidden sm:inline">Apps</a>
            @if (app(); as currentApp) {
              <lucide-icon [img]="ChevronRight" [size]="14" class="text-slate-600 hidden sm:inline" aria-hidden="true"></lucide-icon>
              <span class="text-slate-400 font-mono text-xs truncate hidden md:inline">{{ currentApp.project_id }}</span>
              <lucide-icon [img]="ChevronRight" [size]="14" class="text-slate-600 hidden md:inline" aria-hidden="true"></lucide-icon>
            }
            <h1 class="text-base font-semibold text-slate-100 truncate">
              {{ sectionTitle() }}
            </h1>
          </div>
          @if (app(); as currentApp) {
            <button
              (click)="downloadSecrets()"
              class="bg-sky-400 hover:bg-sky-300 text-slate-950 font-semibold text-xs px-3.5 py-2 rounded-lg transition-colors flex items-center gap-1.5 shrink-0"
            >
              <lucide-icon [img]="Download" [size]="13" aria-hidden="true"></lucide-icon>
              <span>Download Secrets JSON</span>
            </button>
          }
        </header>

        <main class="flex-1 p-8 max-w-5xl w-full mx-auto">
          @if (loading()) {
            <div class="space-y-4 animate-pulse">
              <div class="h-24 rounded-xl bg-slate-900 border border-slate-800"></div>
              <div class="h-52 rounded-xl bg-slate-900 border border-slate-800"></div>
            </div>
          } @else if (error()) {
            <div class="bg-red-950/80 border border-red-900 text-red-200 rounded-xl p-4 text-sm">
              {{ error() }}
            </div>
          } @else {
            @if (app(); as currentApp) {
              @switch (section()) {
              @case ('overview') {
                <div class="space-y-6">
                  <div class="bg-slate-900/90 border border-slate-800 rounded-2xl p-6 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4">
                    <div class="flex items-center gap-4 min-w-0">
                      <div class="w-12 h-12 rounded-xl bg-gradient-to-br from-sky-500/20 to-indigo-500/20 border border-sky-500/30 flex items-center justify-center text-lg font-bold text-sky-300 uppercase shrink-0">
                        {{ currentApp.name.slice(0, 1) }}
                      </div>
                      <div class="min-w-0">
                        <h2 class="text-xl font-semibold text-slate-50 truncate">{{ currentApp.name }}</h2>
                        <p class="text-sm text-slate-400 mt-0.5">
                          Connect your web or Node app using the Firebase JS SDK or Secrets JSON.
                        </p>
                      </div>
                    </div>
                    <button
                      (click)="downloadSecrets()"
                      class="bg-sky-400 hover:bg-sky-300 text-slate-950 font-semibold text-sm px-4 py-2.5 rounded-lg shrink-0 transition-colors flex items-center gap-2"
                    >
                      <lucide-icon [img]="Download" [size]="15" aria-hidden="true"></lucide-icon>
                      <span>Download Secrets JSON</span>
                    </button>
                  </div>

                  @if (secrets(); as sec) {
                    <div class="bg-slate-900/90 border border-slate-800 rounded-2xl p-6">
                      <div class="flex flex-wrap items-center justify-between gap-3 mb-4">
                        <h3 class="text-xs font-semibold text-slate-300 uppercase tracking-wider">
                          SDK Configuration
                        </h3>
                        <div class="flex items-center gap-2">
                          <div class="inline-flex rounded-lg bg-slate-950 p-1 border border-slate-800">
                            <button
                              (click)="sdkTab.set('firebase')"
                              [class]="sdkTab() === 'firebase' ? 'bg-slate-800 text-white px-3 py-1 rounded-md text-xs font-medium' : 'text-slate-400 hover:text-slate-200 px-3 py-1 rounded-md text-xs'"
                            >
                              Firebase JS SDK
                            </button>
                            <button
                              (click)="sdkTab.set('flamebaze')"
                              [class]="sdkTab() === 'flamebaze' ? 'bg-slate-800 text-white px-3 py-1 rounded-md text-xs font-medium' : 'text-slate-400 hover:text-slate-200 px-3 py-1 rounded-md text-xs'"
                            >
                              Secrets JSON
                            </button>
                          </div>
                          <button
                            (click)="copyValue('sdk', sdkSnippet(sec))"
                            class="bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-200 px-3 py-1.5 rounded-lg text-xs font-medium transition-colors flex items-center gap-1.5"
                          >
                            @if (copiedKey() === 'sdk') {
                              <lucide-icon [img]="Check" [size]="13" class="text-emerald-400" aria-hidden="true"></lucide-icon>
                              <span>Copied</span>
                            } @else {
                              <lucide-icon [img]="Copy" [size]="13" aria-hidden="true"></lucide-icon>
                              <span>Copy</span>
                            }
                          </button>
                        </div>
                      </div>

                      <pre class="bg-slate-950 border border-slate-800/90 rounded-xl p-4 text-xs font-mono text-slate-200 overflow-x-auto leading-relaxed"><code [innerHTML]="highlightedSdkSnippet(sec)"></code></pre>
                    </div>
                  }

                  <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                    <button (click)="selectSection('auth')" class="group text-left bg-slate-900/80 hover:bg-slate-900 hover:border-sky-400/50 border border-slate-800 rounded-2xl p-5 transition-all">
                      <div class="w-10 h-10 rounded-xl bg-sky-500/10 border border-sky-500/20 flex items-center justify-center mb-3.5 group-hover:scale-105 transition-transform">
                        <lucide-icon [img]="ShieldCheck" [size]="20" class="text-sky-400" aria-hidden="true"></lucide-icon>
                      </div>
                      <div class="font-semibold text-slate-100 text-sm">Authentication</div>
                      <div class="text-xs text-slate-400 mt-1">Google, Email/Password, Mobile</div>
                    </button>
                    <button (click)="selectSection('flamestore')" class="group text-left bg-slate-900/80 hover:bg-slate-900 hover:border-amber-400/50 border border-slate-800 rounded-2xl p-5 transition-all">
                      <div class="w-10 h-10 rounded-xl bg-amber-500/10 border border-amber-500/20 flex items-center justify-center mb-3.5 group-hover:scale-105 transition-transform">
                        <lucide-icon [img]="Database" [size]="20" class="text-amber-400" aria-hidden="true"></lucide-icon>
                      </div>
                      <div class="font-semibold text-slate-100 text-sm">Flamestore</div>
                      <div class="text-xs text-slate-400 mt-1">Document database &amp; rules</div>
                    </button>
                    <button (click)="selectSection('storage')" class="group text-left bg-slate-900/80 hover:bg-slate-900 hover:border-emerald-400/50 border border-slate-800 rounded-2xl p-5 transition-all">
                      <div class="w-10 h-10 rounded-xl bg-emerald-500/10 border border-emerald-500/20 flex items-center justify-center mb-3.5 group-hover:scale-105 transition-transform">
                        <lucide-icon [img]="HardDrive" [size]="20" class="text-emerald-400" aria-hidden="true"></lucide-icon>
                      </div>
                      <div class="font-semibold text-slate-100 text-sm">Storage</div>
                      <div class="text-xs text-slate-400 mt-1">Object &amp; media buckets</div>
                    </button>
                    <button (click)="selectSection('functions')" class="group text-left bg-slate-900/80 hover:bg-slate-900 hover:border-violet-400/50 border border-slate-800 rounded-2xl p-5 transition-all">
                      <div class="w-10 h-10 rounded-xl bg-violet-500/10 border border-violet-500/20 flex items-center justify-center mb-3.5 group-hover:scale-105 transition-transform">
                        <lucide-icon [img]="Zap" [size]="20" class="text-violet-400" aria-hidden="true"></lucide-icon>
                      </div>
                      <div class="font-semibold text-slate-100 text-sm">Functions</div>
                      <div class="text-xs text-slate-400 mt-1">Serverless triggers &amp; HTTP</div>
                    </button>
                  </div>
                </div>
              }
              @case ('auth') {
                <app-auth-panel
                  [projectId]="currentApp.project_id"
                  [authUrl]="secrets()?.flamebaze?.authUrl || ''"
                />
              }
              @case ('settings') {
                <div class="space-y-6">
                  <div class="bg-slate-900/90 border border-slate-800 rounded-2xl p-6 space-y-5">
                    <div class="flex flex-wrap items-center justify-between gap-3">
                      <div>
                        <h2 class="text-lg font-semibold text-slate-100">Project Credentials</h2>
                        <p class="text-xs text-slate-400 mt-0.5">Identifiers and keys for initializing your client SDKs.</p>
                      </div>
                      <button
                        (click)="downloadSecrets()"
                        class="bg-sky-400 hover:bg-sky-300 text-slate-950 font-semibold text-xs px-3.5 py-2 rounded-lg transition-colors flex items-center gap-1.5"
                      >
                        <lucide-icon [img]="Download" [size]="14" aria-hidden="true"></lucide-icon>
                        <span>Download Secrets JSON</span>
                      </button>
                    </div>

                    <div class="grid grid-cols-1 sm:grid-cols-2 gap-4 text-sm">
                      <div class="bg-slate-950 border border-slate-800 rounded-xl p-4">
                        <div class="text-xs text-slate-400">App Name</div>
                        <div class="font-medium text-slate-100 mt-1.5">{{ currentApp.name }}</div>
                      </div>
                      <div class="bg-slate-950 border border-slate-800 rounded-xl p-4 flex items-center justify-between gap-3">
                        <div class="min-w-0">
                          <div class="text-xs text-slate-400">Project ID</div>
                          <div class="font-mono text-sky-400 mt-1.5 truncate">{{ currentApp.project_id }}</div>
                        </div>
                        <button
                          (click)="copyValue('project_id', currentApp.project_id)"
                          class="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-400 hover:text-slate-200 shrink-0"
                        >
                          <lucide-icon [img]="copiedKey() === 'project_id' ? Check : Copy" [size]="14" [class]="copiedKey() === 'project_id' ? 'text-emerald-400' : ''" aria-hidden="true"></lucide-icon>
                        </button>
                      </div>
                      <div class="bg-slate-950 border border-slate-800 rounded-xl p-4 flex items-center justify-between gap-3">
                        <div class="min-w-0">
                          <div class="text-xs text-slate-400">App ID</div>
                          <div class="font-mono text-slate-200 mt-1.5 truncate">{{ currentApp.id }}</div>
                        </div>
                        <button
                          (click)="copyValue('app_id', currentApp.id)"
                          class="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-400 hover:text-slate-200 shrink-0"
                        >
                          <lucide-icon [img]="copiedKey() === 'app_id' ? Check : Copy" [size]="14" [class]="copiedKey() === 'app_id' ? 'text-emerald-400' : ''" aria-hidden="true"></lucide-icon>
                        </button>
                      </div>
                      <div class="bg-slate-950 border border-slate-800 rounded-xl p-4 flex items-center justify-between gap-3">
                        <div class="min-w-0">
                          <div class="text-xs text-slate-400">Web API Key</div>
                          <div class="font-mono text-slate-200 mt-1.5 truncate">
                            {{ showApiKey() ? currentApp.api_key : '••••••••••••••••••••••••••••' }}
                          </div>
                        </div>
                        <div class="flex items-center gap-1.5 shrink-0">
                          <button
                            (click)="showApiKey.set(!showApiKey())"
                            [title]="showApiKey() ? 'Hide API Key' : 'Reveal API Key'"
                            class="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-400 hover:text-slate-200"
                          >
                            <lucide-icon [img]="showApiKey() ? EyeOff : Eye" [size]="14" aria-hidden="true"></lucide-icon>
                          </button>
                          <button
                            (click)="copyValue('api_key', currentApp.api_key)"
                            title="Copy API Key"
                            class="p-2 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-800 text-slate-400 hover:text-slate-200"
                          >
                            <lucide-icon [img]="copiedKey() === 'api_key' ? Check : Copy" [size]="14" [class]="copiedKey() === 'api_key' ? 'text-emerald-400' : ''" aria-hidden="true"></lucide-icon>
                          </button>
                        </div>
                      </div>
                    </div>
                  </div>

                  @if (secrets(); as sec) {
                    <div class="bg-slate-900/90 border border-slate-800 rounded-2xl p-6 space-y-4">
                      <div>
                        <h3 class="text-sm font-semibold text-slate-100">Service Endpoints</h3>
                        <p class="text-xs text-slate-400 mt-0.5">Base URLs configured for this Flamebaze deployment.</p>
                      </div>
                      <div class="divide-y divide-slate-800 border border-slate-800 rounded-xl bg-slate-950 overflow-hidden">
                        @for (ep of serviceEndpoints(sec); track ep.label) {
                          <div class="px-4 py-3 flex items-center justify-between gap-4 text-xs">
                            <span class="text-slate-400 font-medium w-28 shrink-0">{{ ep.label }}</span>
                            <span class="font-mono text-sky-400 truncate flex-1">{{ ep.url }}</span>
                            <button
                              (click)="copyValue(ep.label, ep.url)"
                              class="text-slate-400 hover:text-slate-200 p-1 rounded transition-colors shrink-0"
                            >
                              <lucide-icon [img]="copiedKey() === ep.label ? Check : Copy" [size]="13" [class]="copiedKey() === ep.label ? 'text-emerald-400' : ''" aria-hidden="true"></lucide-icon>
                            </button>
                          </div>
                        }
                      </div>
                    </div>
                  }
                </div>
              }
              @default {
                <div class="bg-slate-900/90 border border-slate-800 rounded-2xl p-8 space-y-4">
                  <div class="flex items-center justify-between gap-3">
                    <h2 class="text-lg font-semibold text-slate-100">{{ sectionTitle() }}</h2>
                    <span class="text-[11px] font-medium px-2.5 py-1 rounded-full bg-slate-800 text-slate-300 border border-slate-700">
                      Service Active
                    </span>
                  </div>
                  <p class="text-sm text-slate-400">
                    The {{ sectionTitle() }} data explorer UI for <span class="font-mono text-slate-200">{{ currentApp.project_id }}</span> is not wired yet. You can connect directly using the service endpoint below:
                  </p>
                  @if (serviceUrlForSection(); as svcUrl) {
                    <div class="bg-slate-950 border border-slate-800 rounded-xl px-4 py-3 flex items-center justify-between gap-3">
                      <code class="font-mono text-xs text-sky-400 truncate">{{ svcUrl }}</code>
                      <button
                        (click)="copyValue('section_url', svcUrl)"
                        class="bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-200 px-3 py-1.5 rounded-lg text-xs font-medium shrink-0 flex items-center gap-1.5"
                      >
                        <lucide-icon [img]="copiedKey() === 'section_url' ? Check : Copy" [size]="13" [class]="copiedKey() === 'section_url' ? 'text-emerald-400' : ''" aria-hidden="true"></lucide-icon>
                        <span>{{ copiedKey() === 'section_url' ? 'Copied' : 'Copy URL' }}</span>
                      </button>
                    </div>
                  }
                </div>
              }
            }
            }
          }
        </main>
      </div>
    </div>
  `,
})
export class AppWorkspaceComponent implements OnInit {
  private http = inject(HttpClient);
  private route = inject(ActivatedRoute);
  private router = inject(Router);
  private sanitizer = inject(DomSanitizer);

  readonly Flame = Flame;
  readonly Home = Home;
  readonly ShieldCheck = ShieldCheck;
  readonly Database = Database;
  readonly HardDrive = HardDrive;
  readonly Zap = Zap;
  readonly Settings = Settings;
  readonly Download = Download;
  readonly Copy = Copy;
  readonly Check = Check;
  readonly ArrowLeft = ArrowLeft;
  readonly Eye = Eye;
  readonly EyeOff = EyeOff;
  readonly ChevronRight = ChevronRight;

  app = signal<AppRecord | null>(null);
  secrets = signal<AppSecrets | null>(null);
  loading = signal(true);
  error = signal('');
  section = signal<SectionKey>('overview');
  sdkTab = signal<'firebase' | 'flamebaze'>('firebase');
  copiedKey = signal<string | null>(null);
  showApiKey = signal(false);

  ngOnInit() {
    this.route.paramMap.subscribe((params) => {
      const projectId = params.get('projectId') || '';
      const sec = (params.get('section') as SectionKey) || 'overview';
      this.section.set(sec);
      if (projectId && (!this.app() || this.app()?.project_id !== projectId)) {
        this.loadApp(projectId);
      }
    });
  }

  private loadApp(projectId: string) {
    this.loading.set(true);
    this.error.set('');
    this.http.get<AppRecord>(`/api/apps/${encodeURIComponent(projectId)}`).subscribe({
      next: (app) => {
        this.app.set(app);
        this.loading.set(false);
        this.http.get<AppSecrets>(`/api/apps/${encodeURIComponent(projectId)}/secrets`).subscribe({
          next: (sec) => this.secrets.set(sec),
        });
      },
      error: (err) => {
        this.loading.set(false);
        if (err.status === 401) {
          this.router.navigate(['/login']);
          return;
        }
        this.error.set(err.error?.error || 'Failed to load app');
      },
    });
  }

  selectSection(sec: SectionKey) {
    const projectId = this.app()?.project_id;
    this.section.set(sec);
    if (projectId) {
      this.router.navigate(['/apps', projectId, sec]);
    }
  }

  navClass(sec: SectionKey): string {
    const base = 'w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-sm transition-colors text-left';
    return this.section() === sec
      ? `${base} bg-sky-500/15 text-sky-400 font-medium`
      : `${base} text-slate-300 hover:bg-slate-900 hover:text-white`;
  }

  sectionTitle(): string {
    const titles: Record<SectionKey, string> = {
      overview: 'Project Overview',
      auth: 'Authentication',
      flamestore: 'Flamestore',
      storage: 'Storage',
      functions: 'Functions',
      settings: 'Project Settings',
    };
    return titles[this.section()] || 'Project Overview';
  }

  sdkSnippet(sec: AppSecrets): string {
    if (this.sdkTab() === 'flamebaze') {
      return JSON.stringify(sec, null, 2);
    }
    const firebaseConfig = {
      apiKey: sec.apiKey,
      authDomain: sec.authDomain,
      projectId: sec.projectId,
      storageBucket: sec.storageBucket,
      appId: sec.appId,
    };
    return `import { initializeApp } from 'firebase/app';
import { getAuth, connectAuthEmulator } from 'firebase/auth';

const firebaseConfig = ${JSON.stringify(firebaseConfig, null, 2)};

const app = initializeApp(firebaseConfig);
const auth = getAuth(app);
connectAuthEmulator(auth, '${sec.flamebaze.authUrl}');`;
  }

  highlightedSdkSnippet(sec: AppSecrets): SafeHtml {
    const raw = this.sdkSnippet(sec);
    const escaped = raw
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');

    const html =
      this.sdkTab() === 'flamebaze'
        ? escaped.replace(
            /("(\\u[a-zA-Z0-9]{4}|\\[^u]|[^\\"])*"(\s*:)?|\b(true|false|null)\b|-?\d+(?:\.\d*)?(?:[eE][+-]?\d+)?)/g,
            (match) => {
              if (/^"/.test(match)) {
                if (/:$/.test(match)) {
                  const key = match.slice(0, -1);
                  return `<span class="text-sky-300">${key}</span>:`;
                }
                return `<span class="text-emerald-300">${match}</span>`;
              }
              if (/true|false/.test(match)) {
                return `<span class="text-amber-300">${match}</span>`;
              }
              if (/null/.test(match)) {
                return `<span class="text-slate-500">${match}</span>`;
              }
              return `<span class="text-orange-300">${match}</span>`;
            }
          )
        : escaped.replace(
            /('[^']*'|"[^"]*"|\b(?:import|from|const|let|var)\b|\b(?:initializeApp|getAuth|connectAuthEmulator)\b|\b[a-zA-Z_]\w*(?=\s*:))/g,
            (match) => {
              if (match.startsWith("'") || match.startsWith('"')) {
                return `<span class="text-emerald-300">${match}</span>`;
              }
              if (/^(import|from|const|let|var)$/.test(match)) {
                return `<span class="text-violet-400 font-medium">${match}</span>`;
              }
              if (/^(initializeApp|getAuth|connectAuthEmulator)$/.test(match)) {
                return `<span class="text-amber-300">${match}</span>`;
              }
              return `<span class="text-sky-300">${match}</span>`;
            }
          );

    return this.sanitizer.bypassSecurityTrustHtml(html);
  }

  copyValue(key: string, value: string) {
    navigator.clipboard.writeText(value);
    this.copiedKey.set(key);
    setTimeout(() => {
      if (this.copiedKey() === key) {
        this.copiedKey.set(null);
      }
    }, 1800);
  }

  serviceEndpoints(sec: AppSecrets): { label: string; url: string }[] {
    return [
      { label: 'Console', url: sec.flamebaze.consoleUrl },
      { label: 'Auth', url: sec.flamebaze.authUrl },
      { label: 'Flamestore', url: sec.flamebaze.flamestoreUrl },
      { label: 'Storage', url: sec.flamebaze.storageUrl },
      { label: 'Functions', url: sec.flamebaze.functionsUrl },
    ];
  }

  serviceUrlForSection(): string | null {
    const fb = this.secrets()?.flamebaze;
    if (!fb) return null;
    switch (this.section()) {
      case 'flamestore':
        return fb.flamestoreUrl;
      case 'storage':
        return fb.storageUrl;
      case 'functions':
        return fb.functionsUrl;
      default:
        return null;
    }
  }

  downloadSecrets() {
    const sec = this.secrets();
    if (!sec) return;
    const blob = new Blob([JSON.stringify(sec, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${sec.projectId}-secrets.json`;
    a.click();
    URL.revokeObjectURL(url);
  }
}
