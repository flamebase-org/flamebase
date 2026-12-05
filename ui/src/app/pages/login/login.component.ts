import { Component, inject, signal, OnInit } from '@angular/core';
import { CommonModule } from '@angular/common';
import { FormsModule } from '@angular/forms';
import { HttpClient } from '@angular/common/http';
import { Router } from '@angular/router';
import { ConfigService } from '../../config.service';
import { LucideAngularModule, Flame, Eye, EyeOff, ArrowRight, Lock } from 'lucide-angular';

@Component({
  selector: 'app-login',
  standalone: true,
  imports: [CommonModule, FormsModule, LucideAngularModule],
  template: `
    <div class="relative flex items-center justify-center min-h-screen w-full p-4 overflow-hidden bg-slate-950">
      <!-- Ambient background glow -->
      <div class="pointer-events-none absolute -top-40 left-1/2 -translate-x-1/2 w-[640px] h-[360px] rounded-full bg-gradient-to-tr from-orange-500/15 via-sky-500/10 to-transparent blur-3xl"></div>

      <div class="relative w-full max-w-md">
        <div class="bg-slate-900/90 backdrop-blur-xl p-8 sm:p-10 rounded-2xl border border-slate-800 shadow-2xl shadow-black/60">
          <div class="text-center mb-8">
            <div class="inline-flex items-center justify-center w-14 h-14 rounded-2xl bg-gradient-to-br from-orange-500/20 to-amber-500/10 border border-orange-500/30 mb-4 shadow-inner">
              <lucide-icon [img]="Flame" class="text-orange-400" [size]="28" aria-hidden="true"></lucide-icon>
            </div>
            <h1 class="text-2xl font-semibold tracking-tight text-slate-50">Flamebaze Console</h1>
            <p class="text-slate-400 text-sm mt-1">Sign in to manage your apps &amp; services</p>
          </div>

          <form (ngSubmit)="onSubmit()" class="space-y-5">
            @if (errorMessage()) {
              <div class="bg-red-950/80 text-red-200 px-3.5 py-2.5 rounded-lg text-sm border border-red-900/80 flex items-center gap-2">
                <span class="w-1.5 h-1.5 rounded-full bg-red-400 shrink-0"></span>
                <span>{{ errorMessage() }}</span>
              </div>
            }

            <div>
              <label for="username" class="block text-slate-300 text-xs font-medium uppercase tracking-wider mb-2">Username</label>
              <input
                type="text"
                id="username"
                name="username"
                [(ngModel)]="username"
                required
                autocomplete="username"
                placeholder="admin"
                class="w-full px-3.5 py-2.5 bg-slate-950/80 border border-slate-800 rounded-lg text-slate-50 text-sm placeholder-slate-600 outline-none focus:border-sky-400 focus:ring-2 focus:ring-sky-400/20 transition-all"
              />
            </div>

            <div>
              <label for="password" class="block text-slate-300 text-xs font-medium uppercase tracking-wider mb-2">Password</label>
              <div class="relative">
                <input
                  [type]="showPassword() ? 'text' : 'password'"
                  id="password"
                  name="password"
                  [(ngModel)]="password"
                  required
                  autocomplete="current-password"
                  placeholder="••••••••••••"
                  class="w-full pl-3.5 pr-10 py-2.5 bg-slate-950/80 border border-slate-800 rounded-lg text-slate-50 text-sm placeholder-slate-600 outline-none focus:border-sky-400 focus:ring-2 focus:ring-sky-400/20 transition-all"
                />
                <button
                  type="button"
                  (click)="showPassword.set(!showPassword())"
                  [attr.aria-label]="showPassword() ? 'Hide password' : 'Show password'"
                  class="absolute right-2.5 top-1/2 -translate-y-1/2 p-1 text-slate-500 hover:text-slate-300 transition-colors"
                >
                  <lucide-icon [img]="showPassword() ? EyeOff : Eye" [size]="16" aria-hidden="true"></lucide-icon>
                </button>
              </div>
            </div>

            <button
              type="submit"
              [disabled]="loading()"
              class="w-full py-2.5 bg-sky-400 hover:bg-sky-300 disabled:opacity-60 disabled:cursor-not-allowed text-slate-950 rounded-lg font-semibold text-sm transition-all flex items-center justify-center gap-2 shadow-lg shadow-sky-500/10"
            >
              @if (loading()) {
                <span class="w-4 h-4 border-2 border-slate-950/30 border-t-slate-950 rounded-full animate-spin"></span>
                <span>Signing in...</span>
              } @else {
                <lucide-icon [img]="Lock" [size]="15" aria-hidden="true"></lucide-icon>
                <span>Sign In</span>
                <lucide-icon [img]="ArrowRight" [size]="15" aria-hidden="true"></lucide-icon>
              }
            </button>
          </form>
        </div>

        <p class="text-center text-xs text-slate-600 mt-6">
          Self-hosted Firebase-compatible backend console
        </p>
      </div>
    </div>
  `,
})
export class LoginComponent implements OnInit {
  private http = inject(HttpClient);
  private configService = inject(ConfigService);
  private router = inject(Router);

  readonly Flame = Flame;
  readonly Eye = Eye;
  readonly EyeOff = EyeOff;
  readonly ArrowRight = ArrowRight;
  readonly Lock = Lock;

  username = '';
  password = '';
  showPassword = signal(false);
  loading = signal(false);
  errorMessage = signal('');

  ngOnInit() {
    this.configService.loadConfig().subscribe({
      next: (cfg) => {
        if (!cfg.has_admin) {
          this.router.navigate(['/no-admin']);
        }
      },
    });
  }

  onSubmit() {
    if (!this.username || !this.password) {
      this.errorMessage.set('Username and password are required');
      return;
    }

    this.loading.set(true);
    this.errorMessage.set('');

    this.http.post('/api/login', { username: this.username, password: this.password }).subscribe({
      next: () => {
        this.loading.set(false);
        this.router.navigate(['/']);
      },
      error: (err) => {
        this.loading.set(false);
        this.errorMessage.set(err.error?.error || 'Authentication failed');
      },
    });
  }
}
