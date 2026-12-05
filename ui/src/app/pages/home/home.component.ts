import { Component, computed, inject, OnInit, signal } from '@angular/core';
import { CommonModule } from '@angular/common';
import { FormsModule } from '@angular/forms';
import { HttpClient } from '@angular/common/http';
import { Router, RouterLink } from '@angular/router';
import {
  LucideAngularModule,
  Flame,
  LayoutGrid,
  Plus,
  LogOut,
  Search,
  Copy,
  Check,
  ArrowRight,
  X,
  FolderKanban,
} from 'lucide-angular';

interface AdminUser {
  id: string;
  username: string;
  role: string;
}

interface AppRecord {
  id: string;
  name: string;
  project_id: string;
  api_key: string;
  created_at: string;
}

@Component({
  selector: 'app-home',
  standalone: true,
  imports: [CommonModule, FormsModule, RouterLink, LucideAngularModule],
  template: `
    <div class="flex h-screen w-full overflow-hidden bg-slate-950 text-slate-50">
      <!-- Sidebar -->
      <aside class="w-64 shrink-0 h-full overflow-y-auto bg-slate-950 border-r border-slate-800/80 flex flex-col">
        <div class="h-14 px-5 border-b border-slate-800/80 flex items-center gap-2.5 font-semibold text-base text-slate-50">
          <div class="w-7 h-7 rounded-lg bg-gradient-to-br from-orange-500/25 to-amber-500/10 border border-orange-500/30 flex items-center justify-center">
            <lucide-icon [img]="Flame" class="text-orange-400" [size]="16" aria-hidden="true"></lucide-icon>
          </div>
          <span class="tracking-tight">Flamebaze</span>
          <span class="ml-auto text-[10px] font-mono uppercase px-1.5 py-0.5 rounded bg-slate-800 text-slate-400 border border-slate-700/80">Console</span>
        </div>

        <nav class="flex-1 p-3 space-y-1">
          <a
            routerLink="/"
            class="flex items-center justify-between px-3 py-2 rounded-lg text-sm bg-sky-500/10 text-sky-400 border border-sky-500/20 font-medium"
          >
            <span class="flex items-center gap-2.5">
              <lucide-icon [img]="LayoutGrid" [size]="16" aria-hidden="true"></lucide-icon>
              <span>Projects</span>
            </span>
            <span class="text-[11px] font-mono px-1.5 py-0.5 rounded bg-sky-500/15 text-sky-300">
              {{ apps().length }}
            </span>
          </a>
        </nav>

        <div class="p-4 border-t border-slate-800/80 space-y-3">
          @if (currentUser(); as user) {
            <div class="flex items-center gap-2.5">
              <div class="w-8 h-8 rounded-full bg-slate-800 border border-slate-700 flex items-center justify-center text-xs font-semibold text-sky-400 uppercase shrink-0">
                {{ user.username.slice(0, 2) }}
              </div>
              <div class="min-w-0">
                <div class="text-xs font-medium text-slate-200 truncate">{{ user.username }}</div>
                <div class="text-[11px] text-slate-500 capitalize">{{ user.role }}</div>
              </div>
            </div>
          }
          <button
            (click)="logout()"
            class="w-full bg-slate-900 hover:bg-slate-800 text-slate-300 hover:text-white border border-slate-800 px-3 py-1.5 rounded-lg text-xs font-medium transition-colors flex items-center justify-center gap-1.5"
          >
            <lucide-icon [img]="LogOut" [size]="13" aria-hidden="true"></lucide-icon>
            <span>Sign Out</span>
          </button>
        </div>
      </aside>

      <!-- Main Content -->
      <div class="flex-1 flex flex-col min-w-0 h-full overflow-y-auto scroll-smooth">
        <header class="sticky top-0 z-20 shrink-0 h-14 px-8 bg-slate-950/80 backdrop-blur-md border-b border-slate-800/80 flex items-center justify-between gap-4">
          <div class="flex items-center gap-2.5">
            <lucide-icon [img]="FolderKanban" [size]="17" class="text-slate-400" aria-hidden="true"></lucide-icon>
            <h1 class="text-base font-semibold text-slate-100">Your Flamebaze Apps</h1>
          </div>
          <button
            (click)="openCreateModal()"
            class="bg-sky-400 hover:bg-sky-300 text-slate-950 font-semibold text-xs px-3.5 py-2 rounded-lg transition-colors flex items-center gap-1.5 shadow-sm shadow-sky-500/10"
          >
            <lucide-icon [img]="Plus" [size]="14" aria-hidden="true"></lucide-icon>
            <span>Create App</span>
          </button>
        </header>

        <main class="flex-1 p-8 max-w-6xl w-full mx-auto space-y-6">
          <!-- Search & Filter Bar -->
          <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
            <div class="relative w-full max-w-sm">
              <lucide-icon
                [img]="Search"
                [size]="15"
                class="text-slate-500 absolute left-3.5 top-1/2 -translate-y-1/2 pointer-events-none"
                aria-hidden="true"
              ></lucide-icon>
              <input
                type="text"
                [ngModel]="searchTerm()"
                (ngModelChange)="searchTerm.set($event)"
                placeholder="Filter apps by name or project ID..."
                class="w-full pl-9 pr-3 py-2 bg-slate-900 border border-slate-800 rounded-lg text-sm text-slate-100 placeholder-slate-500 outline-none focus:border-sky-400 focus:ring-2 focus:ring-sky-400/15 transition-all"
              />
            </div>
            <div class="text-xs text-slate-500">
              Showing {{ filteredApps().length }} of {{ apps().length }} {{ apps().length === 1 ? 'project' : 'projects' }}
            </div>
          </div>

          @if (loadingApps()) {
            <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-5">
              @for (n of [1, 2, 3]; track n) {
                <div class="min-h-[176px] rounded-xl border border-slate-800 bg-slate-900/60 p-6 animate-pulse">
                  <div class="h-5 w-1/2 bg-slate-800 rounded mb-3"></div>
                  <div class="h-3.5 w-2/3 bg-slate-800/80 rounded"></div>
                </div>
              }
            </div>
          } @else {
            <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-5">
              <!-- Create App Card -->
              <button
                (click)="openCreateModal()"
                class="flex flex-col items-center justify-center min-h-[176px] rounded-xl border-2 border-dashed border-slate-800 hover:border-sky-400/70 bg-slate-900/30 hover:bg-slate-900/80 p-6 text-center transition-all group"
              >
                <div class="w-11 h-11 rounded-xl bg-sky-400/10 border border-sky-400/20 text-sky-400 flex items-center justify-center mb-3 group-hover:scale-105 group-hover:bg-sky-400/20 transition-all">
                  <lucide-icon [img]="Plus" [size]="22" aria-hidden="true"></lucide-icon>
                </div>
                <div class="font-semibold text-slate-100 text-sm">Create New App</div>
                <div class="text-xs text-slate-400 mt-1">Provision credentials &amp; services</div>
              </button>

              <!-- Existing App Cards -->
              @for (app of filteredApps(); track app.id) {
                <a
                  [routerLink]="['/apps', app.project_id, 'overview']"
                  class="group flex flex-col justify-between min-h-[176px] bg-slate-900/80 hover:bg-slate-900 hover:border-sky-400/50 border border-slate-800 rounded-xl p-6 transition-all shadow-sm hover:shadow-lg hover:shadow-black/30"
                >
                  <div>
                    <div class="flex items-start justify-between gap-3 mb-3">
                      <div class="flex items-center gap-3 min-w-0">
                        <div class="w-9 h-9 rounded-lg bg-gradient-to-br from-sky-500/20 to-indigo-500/20 border border-sky-500/25 flex items-center justify-center text-sm font-bold text-sky-300 uppercase shrink-0">
                          {{ app.name.slice(0, 1) }}
                        </div>
                        <div class="min-w-0">
                          <div class="text-base font-semibold text-slate-50 truncate group-hover:text-sky-300 transition-colors">
                            {{ app.name }}
                          </div>
                          <div class="text-[11px] text-slate-500 mt-0.5">
                            Created {{ formatDate(app.created_at) }}
                          </div>
                        </div>
                      </div>
                      <span class="inline-flex items-center gap-1 text-[11px] px-2 py-0.5 rounded-full bg-emerald-500/10 text-emerald-400 border border-emerald-500/20 shrink-0">
                        <span class="w-1.5 h-1.5 rounded-full bg-emerald-400"></span>
                        Active
                      </span>
                    </div>

                    <div class="mt-4 flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-slate-950/80 border border-slate-800/80">
                      <span class="text-xs font-mono text-sky-400 truncate">{{ app.project_id }}</span>
                      <button
                        type="button"
                        (click)="copyProjectId($event, app.project_id)"
                        title="Copy Project ID"
                        class="text-slate-500 hover:text-slate-200 p-0.5 rounded transition-colors shrink-0"
                      >
                        @if (copiedId() === app.project_id) {
                          <lucide-icon [img]="Check" [size]="13" class="text-emerald-400" aria-hidden="true"></lucide-icon>
                        } @else {
                          <lucide-icon [img]="Copy" [size]="13" aria-hidden="true"></lucide-icon>
                        }
                      </button>
                    </div>
                  </div>

                  <div class="text-xs text-slate-400 pt-4 mt-4 border-t border-slate-800/80 flex items-center justify-between group-hover:text-sky-400 transition-colors">
                    <span>Open project workspace</span>
                    <lucide-icon [img]="ArrowRight" [size]="14" class="group-hover:translate-x-0.5 transition-transform" aria-hidden="true"></lucide-icon>
                  </div>
                </a>
              }
            </div>
          }
        </main>
      </div>

      <!-- Create App Modal -->
      @if (showCreateModal()) {
        <div
          (click)="showCreateModal.set(false)"
          class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4"
        >
          <div
            (click)="$event.stopPropagation()"
            class="bg-slate-900 border border-slate-800 rounded-2xl w-full max-w-md p-6 shadow-2xl shadow-black/70"
          >
            <div class="flex items-start justify-between gap-4 mb-5">
              <div>
                <h2 class="text-lg font-semibold text-slate-50">Create a new app</h2>
                <p class="text-xs text-slate-400 mt-1">Generate API credentials and SDK config for your project.</p>
              </div>
              <button
                type="button"
                (click)="showCreateModal.set(false)"
                class="text-slate-500 hover:text-slate-200 p-1 rounded-lg hover:bg-slate-800 transition-colors"
              >
                <lucide-icon [img]="X" [size]="16" aria-hidden="true"></lucide-icon>
              </button>
            </div>

            <form (ngSubmit)="createApp()" class="space-y-4">
              @if (createError()) {
                <div class="bg-red-950/80 border border-red-900 text-red-200 text-xs px-3 py-2 rounded-lg">
                  {{ createError() }}
                </div>
              }

              <div>
                <label class="block text-xs font-medium text-slate-300 mb-1.5">App Name</label>
                <input
                  type="text"
                  name="appName"
                  [(ngModel)]="newAppName"
                  required
                  placeholder="My Awesome App"
                  class="w-full px-3.5 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm text-slate-50 placeholder-slate-600 outline-none focus:border-sky-400 focus:ring-2 focus:ring-sky-400/20"
                />
              </div>

              <div>
                <label class="block text-xs font-medium text-slate-300 mb-1.5">Project ID <span class="text-slate-500 font-normal">(optional)</span></label>
                <input
                  type="text"
                  name="projectId"
                  [(ngModel)]="newProjectId"
                  [placeholder]="slugPreview() || 'my-awesome-app'"
                  class="w-full px-3.5 py-2 bg-slate-950 border border-slate-800 rounded-lg text-sm font-mono text-slate-50 placeholder-slate-600 outline-none focus:border-sky-400 focus:ring-2 focus:ring-sky-400/20"
                />
              </div>

              <div class="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  (click)="showCreateModal.set(false)"
                  class="px-4 py-2 rounded-lg text-xs font-medium bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-200 transition-colors"
                >
                  Cancel
                </button>
                <button
                  type="submit"
                  [disabled]="creating()"
                  class="px-4 py-2 rounded-lg text-xs font-semibold bg-sky-400 hover:bg-sky-300 disabled:opacity-60 text-slate-950 transition-colors"
                >
                  {{ creating() ? 'Creating...' : 'Create App' }}
                </button>
              </div>
            </form>
          </div>
        </div>
      }
    </div>
  `,
})
export class HomeComponent implements OnInit {
  private http = inject(HttpClient);
  private router = inject(Router);

  readonly Flame = Flame;
  readonly LayoutGrid = LayoutGrid;
  readonly Plus = Plus;
  readonly LogOut = LogOut;
  readonly Search = Search;
  readonly Copy = Copy;
  readonly Check = Check;
  readonly ArrowRight = ArrowRight;
  readonly X = X;
  readonly FolderKanban = FolderKanban;

  currentUser = signal<AdminUser | null>(null);
  apps = signal<AppRecord[]>([]);
  searchTerm = signal('');
  copiedId = signal<string | null>(null);
  loadingApps = signal(true);

  filteredApps = computed(() => {
    const q = this.searchTerm().trim().toLowerCase();
    if (!q) return this.apps();
    return this.apps().filter(
      (a) => a.name.toLowerCase().includes(q) || a.project_id.toLowerCase().includes(q)
    );
  });

  showCreateModal = signal(false);
  newAppName = '';
  newProjectId = '';
  creating = signal(false);
  createError = signal('');

  ngOnInit() {
    this.http.get<AdminUser>('/api/me').subscribe({
      next: (user) => {
        this.currentUser.set(user);
        this.loadApps();
      },
      error: () => this.router.navigate(['/login']),
    });
  }

  loadApps() {
    this.loadingApps.set(true);
    this.http.get<{ apps: AppRecord[] }>('/api/apps').subscribe({
      next: (res) => {
        this.apps.set(res.apps);
        this.loadingApps.set(false);
      },
      error: () => this.loadingApps.set(false),
    });
  }

  openCreateModal() {
    this.newAppName = '';
    this.newProjectId = '';
    this.createError.set('');
    this.showCreateModal.set(true);
  }

  createApp() {
    if (!this.newAppName.trim()) {
      this.createError.set('App name is required');
      return;
    }
    this.creating.set(true);
    this.createError.set('');

    this.http
      .post<AppRecord>('/api/apps', {
        name: this.newAppName.trim(),
        project_id: this.newProjectId.trim() || null,
      })
      .subscribe({
        next: (app) => {
          this.creating.set(false);
          this.showCreateModal.set(false);
          this.router.navigate(['/apps', app.project_id, 'overview']);
        },
        error: (err) => {
          this.creating.set(false);
          this.createError.set(err.error?.error || 'Failed to create app');
        },
      });
  }

  copyProjectId(event: Event, projectId: string) {
    event.preventDefault();
    event.stopPropagation();
    navigator.clipboard.writeText(projectId);
    this.copiedId.set(projectId);
    setTimeout(() => {
      if (this.copiedId() === projectId) {
        this.copiedId.set(null);
      }
    }, 1800);
  }

  slugPreview(): string {
    return this.newAppName
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, '');
  }

  formatDate(iso: string): string {
    try {
      return new Date(iso).toLocaleDateString(undefined, {
        month: 'short',
        day: 'numeric',
        year: 'numeric',
      });
    } catch {
      return iso;
    }
  }

  logout() {
    this.http.post('/api/logout', {}).subscribe({
      next: () => this.router.navigate(['/login']),
      error: () => this.router.navigate(['/login']),
    });
  }
}
