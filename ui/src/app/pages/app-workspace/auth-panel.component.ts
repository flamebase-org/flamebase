import { Component, effect, inject, input, signal } from '@angular/core';
import { CommonModule } from '@angular/common';
import { FormsModule } from '@angular/forms';
import { HttpClient, HttpParams } from '@angular/common/http';
import {
  LucideAngularModule,
  Users,
  KeyRound,
  Mail,
  Phone,
  Globe,
  Copy,
  Check,
  Plus,
  Search,
  Trash2,
  Ban,
  CheckCircle2,
  RefreshCw,
  X,
  ChevronLeft,
  ChevronRight,
  Lock,
  Pencil,
  ChevronDown,
} from 'lucide-angular';

export interface AuthProvidersConfig {
  email_password_enabled: boolean;
  email_enumeration_protection: boolean;
  google_enabled: boolean;
  google_client_id: string;
  google_client_secret: string;
  phone_password_enabled: boolean;
  phone_otp_enabled: boolean;
  updated_at?: string;
}

export interface AppUserRecord {
  uid: string;
  app_id: string;
  email: string | null;
  phone: string | null;
  display_name: string | null;
  providers: string[];
  disabled: boolean;
  created_at: string;
  last_sign_in_at: string | null;
}

interface PaginatedAppUsers {
  users: AppUserRecord[];
  total: number;
  page: number;
  page_size: number;
}

type AuthTab = 'users' | 'providers';

@Component({
  selector: 'app-auth-panel',
  standalone: true,
  imports: [CommonModule, FormsModule, LucideAngularModule],
  template: `
    <div class="space-y-6">
      <!-- Firebase-style Sub-navigation tabs -->
      <div class="border-b border-slate-800 flex items-center justify-between gap-4">
        <div class="flex items-center gap-6">
          <button
            (click)="activeTab.set('users')"
            [class]="tabClass('users')"
          >
            <lucide-icon [img]="Users" [size]="15" aria-hidden="true"></lucide-icon>
            <span>Users</span>
            <span class="text-[11px] font-mono px-1.5 py-0.5 rounded-full bg-slate-800 text-slate-300">
              {{ totalUsers() }}
            </span>
          </button>
          <button
            (click)="activeTab.set('providers')"
            [class]="tabClass('providers')"
          >
            <lucide-icon [img]="KeyRound" [size]="15" aria-hidden="true"></lucide-icon>
            <span>Sign-in method</span>
          </button>
        </div>
      </div>

      @if (activeTab() === 'users') {
        <!-- Firebase-style Users Card (Toolbar + Table + Pagination) -->
        <div class="space-y-4">
          @if (usersError()) {
            <div class="bg-red-950/80 border border-red-900 text-red-200 rounded-xl p-3 text-sm">
              {{ usersError() }}
            </div>
          }

          <div class="bg-slate-900/90 border border-slate-800 rounded-2xl overflow-hidden shadow-sm">
            <!-- Card Toolbar -->
            <div class="px-5 py-4 border-b border-slate-800 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3 bg-slate-900/60">
              <form (submit)="onSearchSubmit($event)" class="flex items-center gap-2 flex-1 max-w-lg">
                <div class="relative flex-1">
                  <lucide-icon
                    [img]="Search"
                    [size]="15"
                    class="text-slate-500 absolute left-3.5 top-1/2 -translate-y-1/2 pointer-events-none"
                    aria-hidden="true"
                  ></lucide-icon>
                  <input
                    type="text"
                    [(ngModel)]="searchQuery"
                    name="searchQuery"
                    placeholder="Search by email address, phone number, or user UID"
                    class="w-full bg-slate-950 border border-slate-800 focus:border-sky-400 focus:ring-2 focus:ring-sky-400/15 rounded-lg pl-9 pr-3 py-2 text-sm text-slate-100 placeholder-slate-500 outline-none"
                  />
                </div>
                <button
                  type="submit"
                  class="bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-200 text-xs font-medium px-3 py-2 rounded-lg transition-colors"
                >
                  Search
                </button>
                <button
                  type="button"
                  (click)="loadUsers()"
                  title="Refresh users"
                  class="bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-300 p-2 rounded-lg transition-colors"
                >
                  <lucide-icon [img]="RefreshCw" [size]="15" aria-hidden="true"></lucide-icon>
                </button>
              </form>

              <button
                (click)="openAddUserModal()"
                class="bg-sky-400 hover:bg-sky-300 text-slate-950 font-semibold text-xs px-4 py-2 rounded-lg transition-colors flex items-center gap-1.5 shrink-0"
              >
                <lucide-icon [img]="Plus" [size]="14" aria-hidden="true"></lucide-icon>
                <span>Add user</span>
              </button>
            </div>

            <!-- Users Table -->
            <div class="overflow-x-auto">
              <table class="w-full text-left text-sm">
                <thead class="bg-slate-950/60 border-b border-slate-800 text-[11px] uppercase tracking-wider text-slate-400">
                  <tr>
                    <th class="px-5 py-3 font-medium">Identifier</th>
                    <th class="px-4 py-3 font-medium">Providers</th>
                    <th class="px-4 py-3 font-medium">Created</th>
                    <th class="px-4 py-3 font-medium">Signed In</th>
                    <th class="px-4 py-3 font-medium">User UID</th>
                    <th class="px-5 py-3 font-medium text-right">Actions</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-slate-800/80">
                  @if (usersLoading()) {
                    <tr>
                      <td colspan="6" class="px-5 py-10 text-center text-slate-400 text-sm">
                        Loading users...
                      </td>
                    </tr>
                  } @else if (users().length === 0) {
                    <tr>
                      <td colspan="6" class="px-5 py-14 text-center">
                        <div class="w-11 h-11 rounded-xl bg-slate-800/80 border border-slate-700/80 flex items-center justify-center mx-auto mb-3 text-slate-400">
                          <lucide-icon [img]="Users" [size]="20" aria-hidden="true"></lucide-icon>
                        </div>
                        <div class="text-sm font-medium text-slate-200">No users for this project yet</div>
                        <div class="text-xs text-slate-400 mt-1 mb-4">
                          Add a test user or let users sign up via the Firebase JS SDK.
                        </div>
                        <button
                          (click)="openAddUserModal()"
                          class="bg-sky-400 hover:bg-sky-300 text-slate-950 font-semibold text-xs px-3.5 py-2 rounded-lg inline-flex items-center gap-1.5"
                        >
                          <lucide-icon [img]="Plus" [size]="14" aria-hidden="true"></lucide-icon>
                          <span>Add user</span>
                        </button>
                      </td>
                    </tr>
                  } @else {
                    @for (user of users(); track user.uid) {
                      <tr class="hover:bg-slate-950/50 transition-colors">
                        <td class="px-5 py-3.5">
                          <div class="flex items-center gap-2">
                            <span class="text-slate-100 font-medium">
                              {{ user.email || user.phone || '—' }}
                            </span>
                            @if (user.disabled) {
                              <span class="px-1.5 py-0.5 rounded text-[10px] font-semibold uppercase bg-amber-500/15 text-amber-300 border border-amber-500/30">
                                Disabled
                              </span>
                            }
                          </div>
                          @if (user.email && user.phone) {
                            <div class="text-xs text-slate-400 mt-0.5">{{ user.phone }}</div>
                          }
                          @if (user.display_name) {
                            <div class="text-xs text-slate-500 mt-0.5">{{ user.display_name }}</div>
                          }
                        </td>
                        <td class="px-4 py-3.5">
                          <div class="flex flex-wrap gap-1.5">
                            @for (prov of user.providers; track prov) {
                              <span [class]="providerBadgeClass(prov)">
                                {{ providerLabel(prov) }}
                              </span>
                            }
                          </div>
                        </td>
                        <td class="px-4 py-3.5 text-xs text-slate-300 whitespace-nowrap">
                          {{ formatTimestamp(user.created_at) }}
                        </td>
                        <td class="px-4 py-3.5 text-xs text-slate-400 whitespace-nowrap">
                          {{ user.last_sign_in_at ? formatTimestamp(user.last_sign_in_at) : '—' }}
                        </td>
                        <td class="px-4 py-3.5 font-mono text-xs text-slate-400">
                          <div class="flex items-center gap-1.5">
                            <span class="truncate max-w-[130px]" [title]="user.uid">{{ user.uid }}</span>
                            <button
                              (click)="copyText(user.uid, 'uid-' + user.uid)"
                              class="text-slate-500 hover:text-sky-400 p-1 rounded transition-colors"
                              title="Copy UID"
                            >
                              <lucide-icon
                                [img]="copiedKey() === 'uid-' + user.uid ? Check : Copy"
                                [size]="13"
                                [class]="copiedKey() === 'uid-' + user.uid ? 'text-emerald-400' : ''"
                                aria-hidden="true"
                              ></lucide-icon>
                            </button>
                          </div>
                        </td>
                        <td class="px-5 py-3.5 text-right">
                          <div class="inline-flex items-center gap-1">
                            <button
                              (click)="toggleUserDisabled(user)"
                              [title]="user.disabled ? 'Enable account' : 'Disable account'"
                              class="p-1.5 rounded-lg text-slate-400 hover:text-amber-300 hover:bg-slate-800 transition-colors"
                            >
                              <lucide-icon
                                [img]="user.disabled ? CheckCircle2 : Ban"
                                [size]="15"
                                aria-hidden="true"
                              ></lucide-icon>
                            </button>
                            <button
                              (click)="openResetPasswordModal(user)"
                              title="Reset password"
                              class="p-1.5 rounded-lg text-slate-400 hover:text-sky-400 hover:bg-slate-800 transition-colors"
                            >
                              <lucide-icon [img]="Lock" [size]="15" aria-hidden="true"></lucide-icon>
                            </button>
                            <button
                              (click)="openDeleteModal(user)"
                              title="Delete account"
                              class="p-1.5 rounded-lg text-slate-400 hover:text-red-400 hover:bg-slate-800 transition-colors"
                            >
                              <lucide-icon [img]="Trash2" [size]="15" aria-hidden="true"></lucide-icon>
                            </button>
                          </div>
                        </td>
                      </tr>
                    }
                  }
                </tbody>
              </table>
            </div>

            <!-- Pagination Footer -->
            <div class="px-5 py-3 bg-slate-950/50 border-t border-slate-800 flex items-center justify-between text-xs text-slate-400">
              <div>
                @if (totalUsers() > 0) {
                  Showing {{ pageStart() }}–{{ pageEnd() }} of {{ totalUsers() }} users
                } @else {
                  0 users
                }
              </div>
              <div class="flex items-center gap-2">
                <button
                  (click)="prevPage()"
                  [disabled]="page() <= 1"
                  class="px-2.5 py-1 rounded-lg border border-slate-800 bg-slate-900 hover:bg-slate-800 disabled:opacity-40 disabled:pointer-events-none text-slate-200 flex items-center gap-1"
                >
                  <lucide-icon [img]="ChevronLeft" [size]="13" aria-hidden="true"></lucide-icon>
                  Prev
                </button>
                <span class="text-slate-300">Page {{ page() }} of {{ totalPages() }}</span>
                <button
                  (click)="nextPage()"
                  [disabled]="page() >= totalPages()"
                  class="px-2.5 py-1 rounded-lg border border-slate-800 bg-slate-900 hover:bg-slate-800 disabled:opacity-40 disabled:pointer-events-none text-slate-200 flex items-center gap-1"
                >
                  Next
                  <lucide-icon [img]="ChevronRight" [size]="13" aria-hidden="true"></lucide-icon>
                </button>
              </div>
            </div>
          </div>
        </div>
      } @else {
        <!-- Firebase-style Sign-in Method Tab (Provider Table + Expandable Config) -->
        <div class="space-y-4">
          @if (providersLoading()) {
            <div class="bg-slate-900/90 border border-slate-800 rounded-2xl p-6 text-sm text-slate-400">
              Loading sign-in providers...
            </div>
          } @else {
            @if (providersError()) {
              <div class="bg-red-950/80 border border-red-900 text-red-200 rounded-xl p-3 text-sm">
                {{ providersError() }}
              </div>
            }
            @if (providersSaved()) {
              <div class="bg-emerald-950/70 border border-emerald-800 text-emerald-200 rounded-xl p-3 text-sm flex items-center gap-2">
                <lucide-icon [img]="CheckCircle2" [size]="16" class="text-emerald-400" aria-hidden="true"></lucide-icon>
                <span>Sign-in provider settings saved.</span>
              </div>
            }

            <div class="bg-slate-900/90 border border-slate-800 rounded-2xl overflow-hidden">
              <div class="px-5 py-3.5 bg-slate-950/60 border-b border-slate-800 grid grid-cols-12 text-[11px] uppercase tracking-wider text-slate-400 font-medium">
                <div class="col-span-6">Provider</div>
                <div class="col-span-4">Status</div>
                <div class="col-span-2 text-right">Configure</div>
              </div>

              <div class="divide-y divide-slate-800">
                <!-- Email / Password Row -->
                <div>
                  <button
                    type="button"
                    (click)="toggleProviderExpand('email')"
                    class="w-full px-5 py-4 grid grid-cols-12 items-center text-left hover:bg-slate-950/40 transition-colors"
                  >
                    <div class="col-span-6 flex items-center gap-3">
                      <div class="w-9 h-9 rounded-lg bg-sky-500/10 border border-sky-500/20 text-sky-400 flex items-center justify-center shrink-0">
                        <lucide-icon [img]="Mail" [size]="17" aria-hidden="true"></lucide-icon>
                      </div>
                      <div>
                        <div class="text-sm font-semibold text-slate-100">Email / Password</div>
                        <div class="text-xs text-slate-400">Email &amp; password sign-up and sign-in</div>
                      </div>
                    </div>
                    <div class="col-span-4">
                      <span [class]="statusPillClass(providersForm.email_password_enabled)">
                        <span [class]="statusDotClass(providersForm.email_password_enabled)"></span>
                        {{ providersForm.email_password_enabled ? 'Enabled' : 'Disabled' }}
                      </span>
                    </div>
                    <div class="col-span-2 flex justify-end text-slate-400">
                      <lucide-icon
                        [img]="expandedProvider() === 'email' ? ChevronDown : Pencil"
                        [size]="15"
                        aria-hidden="true"
                      ></lucide-icon>
                    </div>
                  </button>

                  @if (expandedProvider() === 'email') {
                    <div class="px-5 py-5 bg-slate-950/60 border-t border-slate-800/80 space-y-4">
                      <div class="flex items-center justify-between gap-4">
                        <div>
                          <div class="text-sm font-medium text-slate-200">Enable Email / Password</div>
                          <div class="text-xs text-slate-400">Allow users to sign up using their email address and password.</div>
                        </div>
                        <label class="inline-flex items-center cursor-pointer shrink-0">
                          <input type="checkbox" [(ngModel)]="providersForm.email_password_enabled" class="sr-only peer" />
                          <div class="w-10 h-5 bg-slate-700 rounded-full peer peer-checked:bg-sky-400 relative transition-colors after:content-[''] after:absolute after:top-0.5 after:left-0.5 after:bg-white after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:after:translate-x-5"></div>
                        </label>
                      </div>
                      <div class="flex items-center justify-between gap-4 pt-3 border-t border-slate-800/80">
                        <div>
                          <div class="text-sm font-medium text-slate-200">Email enumeration protection</div>
                          <div class="text-xs text-slate-400">Prevent attackers from checking whether an email is registered.</div>
                        </div>
                        <label class="inline-flex items-center cursor-pointer shrink-0">
                          <input type="checkbox" [(ngModel)]="providersForm.email_enumeration_protection" class="sr-only peer" />
                          <div class="w-10 h-5 bg-slate-700 rounded-full peer peer-checked:bg-sky-400 relative transition-colors after:content-[''] after:absolute after:top-0.5 after:left-0.5 after:bg-white after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:after:translate-x-5"></div>
                        </label>
                      </div>
                      <div class="flex justify-end gap-2 pt-2">
                        <button
                          type="button"
                          (click)="saveProviders()"
                          [disabled]="providersSaving()"
                          class="bg-sky-400 hover:bg-sky-300 disabled:opacity-50 text-slate-950 font-semibold text-xs px-4 py-2 rounded-lg"
                        >
                          {{ providersSaving() ? 'Saving...' : 'Save' }}
                        </button>
                      </div>
                    </div>
                  }
                </div>

                <!-- Google OAuth Row -->
                <div>
                  <button
                    type="button"
                    (click)="toggleProviderExpand('google')"
                    class="w-full px-5 py-4 grid grid-cols-12 items-center text-left hover:bg-slate-950/40 transition-colors"
                  >
                    <div class="col-span-6 flex items-center gap-3">
                      <div class="w-9 h-9 rounded-lg bg-emerald-500/10 border border-emerald-500/20 text-emerald-400 flex items-center justify-center shrink-0">
                        <lucide-icon [img]="Globe" [size]="17" aria-hidden="true"></lucide-icon>
                      </div>
                      <div>
                        <div class="text-sm font-semibold text-slate-100">Google</div>
                        <div class="text-xs text-slate-400">OAuth 2.0 Web Client Sign-In</div>
                      </div>
                    </div>
                    <div class="col-span-4">
                      <span [class]="statusPillClass(providersForm.google_enabled)">
                        <span [class]="statusDotClass(providersForm.google_enabled)"></span>
                        {{ providersForm.google_enabled ? 'Enabled' : 'Disabled' }}
                      </span>
                    </div>
                    <div class="col-span-2 flex justify-end text-slate-400">
                      <lucide-icon
                        [img]="expandedProvider() === 'google' ? ChevronDown : Pencil"
                        [size]="15"
                        aria-hidden="true"
                      ></lucide-icon>
                    </div>
                  </button>

                  @if (expandedProvider() === 'google') {
                    <div class="px-5 py-5 bg-slate-950/60 border-t border-slate-800/80 space-y-4">
                      <div class="flex items-center justify-between gap-4">
                        <div>
                          <div class="text-sm font-medium text-slate-200">Enable Google Sign-In</div>
                          <div class="text-xs text-slate-400">Authenticate users with their Google account.</div>
                        </div>
                        <label class="inline-flex items-center cursor-pointer shrink-0">
                          <input type="checkbox" [(ngModel)]="providersForm.google_enabled" class="sr-only peer" />
                          <div class="w-10 h-5 bg-slate-700 rounded-full peer peer-checked:bg-sky-400 relative transition-colors after:content-[''] after:absolute after:top-0.5 after:left-0.5 after:bg-white after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:after:translate-x-5"></div>
                        </label>
                      </div>

                      <div class="grid grid-cols-1 sm:grid-cols-2 gap-4 pt-2">
                        <div>
                          <label class="block text-xs font-medium text-slate-300 mb-1.5">Web Client ID</label>
                          <input
                            type="text"
                            [(ngModel)]="providersForm.google_client_id"
                            placeholder="123456789-abc.apps.googleusercontent.com"
                            class="w-full bg-slate-900 border border-slate-800 focus:border-sky-400 rounded-lg px-3 py-2 text-sm text-slate-100 placeholder-slate-500 outline-none font-mono"
                          />
                        </div>
                        <div>
                          <label class="block text-xs font-medium text-slate-300 mb-1.5">Web Client Secret</label>
                          <input
                            type="password"
                            [(ngModel)]="providersForm.google_client_secret"
                            placeholder="GOCSPX-..."
                            class="w-full bg-slate-900 border border-slate-800 focus:border-sky-400 rounded-lg px-3 py-2 text-sm text-slate-100 placeholder-slate-500 outline-none font-mono"
                          />
                        </div>
                      </div>

                      <div class="bg-slate-900 border border-slate-800 rounded-lg p-3 flex items-center justify-between gap-3">
                        <div class="min-w-0">
                          <div class="text-[11px] uppercase tracking-wider text-slate-400 font-medium">
                            Authorized Redirect URI
                          </div>
                          <div class="text-xs font-mono text-sky-300 truncate mt-0.5">
                            {{ googleRedirectUri() }}
                          </div>
                        </div>
                        <button
                          type="button"
                          (click)="copyText(googleRedirectUri(), 'redirect-uri')"
                          class="shrink-0 bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-200 text-xs px-2.5 py-1.5 rounded-lg flex items-center gap-1.5"
                        >
                          <lucide-icon [img]="copiedKey() === 'redirect-uri' ? Check : Copy" [size]="13" aria-hidden="true"></lucide-icon>
                          <span>{{ copiedKey() === 'redirect-uri' ? 'Copied' : 'Copy' }}</span>
                        </button>
                      </div>

                      <div class="flex justify-end gap-2 pt-2">
                        <button
                          type="button"
                          (click)="saveProviders()"
                          [disabled]="providersSaving()"
                          class="bg-sky-400 hover:bg-sky-300 disabled:opacity-50 text-slate-950 font-semibold text-xs px-4 py-2 rounded-lg"
                        >
                          {{ providersSaving() ? 'Saving...' : 'Save' }}
                        </button>
                      </div>
                    </div>
                  }
                </div>

                <!-- Phone Row -->
                <div>
                  <button
                    type="button"
                    (click)="toggleProviderExpand('phone')"
                    class="w-full px-5 py-4 grid grid-cols-12 items-center text-left hover:bg-slate-950/40 transition-colors"
                  >
                    <div class="col-span-6 flex items-center gap-3">
                      <div class="w-9 h-9 rounded-lg bg-violet-500/10 border border-violet-500/20 text-violet-400 flex items-center justify-center shrink-0">
                        <lucide-icon [img]="Phone" [size]="17" aria-hidden="true"></lucide-icon>
                      </div>
                      <div>
                        <div class="text-sm font-semibold text-slate-100">Phone</div>
                        <div class="text-xs text-slate-400">Mobile number + password &amp; SMS OTP</div>
                      </div>
                    </div>
                    <div class="col-span-4">
                      <span [class]="statusPillClass(providersForm.phone_password_enabled || providersForm.phone_otp_enabled)">
                        <span [class]="statusDotClass(providersForm.phone_password_enabled || providersForm.phone_otp_enabled)"></span>
                        {{ (providersForm.phone_password_enabled || providersForm.phone_otp_enabled) ? 'Enabled' : 'Disabled' }}
                      </span>
                    </div>
                    <div class="col-span-2 flex justify-end text-slate-400">
                      <lucide-icon
                        [img]="expandedProvider() === 'phone' ? ChevronDown : Pencil"
                        [size]="15"
                        aria-hidden="true"
                      ></lucide-icon>
                    </div>
                  </button>

                  @if (expandedProvider() === 'phone') {
                    <div class="px-5 py-5 bg-slate-950/60 border-t border-slate-800/80 space-y-4">
                      <div class="flex items-center justify-between gap-4">
                        <div>
                          <div class="text-sm font-medium text-slate-200">Phone + Password</div>
                          <div class="text-xs text-slate-400">Allow users to register and sign in with an E.164 phone number and password.</div>
                        </div>
                        <label class="inline-flex items-center cursor-pointer shrink-0">
                          <input type="checkbox" [(ngModel)]="providersForm.phone_password_enabled" class="sr-only peer" />
                          <div class="w-10 h-5 bg-slate-700 rounded-full peer peer-checked:bg-sky-400 relative transition-colors after:content-[''] after:absolute after:top-0.5 after:left-0.5 after:bg-white after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:after:translate-x-5"></div>
                        </label>
                      </div>
                      <div class="flex items-center justify-between gap-4 pt-3 border-t border-slate-800/80">
                        <div>
                          <div class="text-sm font-medium text-slate-200">Phone OTP Mode</div>
                          <div class="text-xs text-slate-400">Enable one-time verification code sign-in via SMS gateway.</div>
                        </div>
                        <label class="inline-flex items-center cursor-pointer shrink-0">
                          <input type="checkbox" [(ngModel)]="providersForm.phone_otp_enabled" class="sr-only peer" />
                          <div class="w-10 h-5 bg-slate-700 rounded-full peer peer-checked:bg-sky-400 relative transition-colors after:content-[''] after:absolute after:top-0.5 after:left-0.5 after:bg-white after:rounded-full after:h-4 after:w-4 after:transition-all peer-checked:after:translate-x-5"></div>
                        </label>
                      </div>
                      <div class="flex justify-end gap-2 pt-2">
                        <button
                          type="button"
                          (click)="saveProviders()"
                          [disabled]="providersSaving()"
                          class="bg-sky-400 hover:bg-sky-300 disabled:opacity-50 text-slate-950 font-semibold text-xs px-4 py-2 rounded-lg"
                        >
                          {{ providersSaving() ? 'Saving...' : 'Save' }}
                        </button>
                      </div>
                    </div>
                  }
                </div>
              </div>
            </div>
          }
        </div>
      }
    </div>

    <!-- Add User Modal -->
    @if (showAddModal()) {
      <div class="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
        <div class="bg-slate-800 border border-slate-700 rounded-xl w-full max-w-md p-6 space-y-4">
          <div class="flex items-center justify-between">
            <h3 class="text-base font-semibold text-slate-100">Add User</h3>
            <button (click)="showAddModal.set(false)" class="text-slate-400 hover:text-slate-200">
              <lucide-icon [img]="X" [size]="18" aria-hidden="true"></lucide-icon>
            </button>
          </div>

          @if (modalError()) {
            <div class="bg-red-950 border border-red-900 text-red-200 rounded-lg p-2.5 text-xs">
              {{ modalError() }}
            </div>
          }

          <div class="flex gap-2 bg-slate-900 p-1 rounded-lg">
            <button
              type="button"
              (click)="addUserMode = 'email'"
              [class]="addUserMode === 'email' ? 'flex-1 bg-slate-700 text-white text-xs font-medium py-1.5 rounded-md' : 'flex-1 text-slate-400 text-xs py-1.5 rounded-md'"
            >
              Email / Password
            </button>
            <button
              type="button"
              (click)="addUserMode = 'phone'"
              [class]="addUserMode === 'phone' ? 'flex-1 bg-slate-700 text-white text-xs font-medium py-1.5 rounded-md' : 'flex-1 text-slate-400 text-xs py-1.5 rounded-md'"
            >
              Phone / Password
            </button>
          </div>

          <form (submit)="submitAddUser($event)" class="space-y-3">
            @if (addUserMode === 'email') {
              <div>
                <label class="block text-xs font-medium text-slate-300 mb-1">Email</label>
                <input
                  type="email"
                  required
                  [(ngModel)]="addUserEmail"
                  name="addUserEmail"
                  placeholder="user@example.com"
                  class="w-full bg-slate-950 border border-slate-700 focus:border-sky-400 rounded-lg px-3 py-2 text-sm text-slate-100 outline-none"
                />
              </div>
            } @else {
              <div>
                <label class="block text-xs font-medium text-slate-300 mb-1">Phone Number</label>
                <input
                  type="tel"
                  required
                  [(ngModel)]="addUserPhone"
                  name="addUserPhone"
                  placeholder="+15550100"
                  class="w-full bg-slate-950 border border-slate-700 focus:border-sky-400 rounded-lg px-3 py-2 text-sm text-slate-100 outline-none"
                />
              </div>
            }

            <div>
              <label class="block text-xs font-medium text-slate-300 mb-1">Password</label>
              <input
                type="password"
                required
                minlength="6"
                [(ngModel)]="addUserPassword"
                name="addUserPassword"
                placeholder="Minimum 6 characters"
                class="w-full bg-slate-950 border border-slate-700 focus:border-sky-400 rounded-lg px-3 py-2 text-sm text-slate-100 outline-none"
              />
            </div>

            <div>
              <label class="block text-xs font-medium text-slate-300 mb-1">Display Name (optional)</label>
              <input
                type="text"
                [(ngModel)]="addUserDisplayName"
                name="addUserDisplayName"
                placeholder="Jane Doe"
                class="w-full bg-slate-950 border border-slate-700 focus:border-sky-400 rounded-lg px-3 py-2 text-sm text-slate-100 outline-none"
              />
            </div>

            <div class="flex justify-end gap-2 pt-2">
              <button
                type="button"
                (click)="showAddModal.set(false)"
                class="px-3.5 py-2 text-xs font-medium text-slate-300 hover:text-white"
              >
                Cancel
              </button>
              <button
                type="submit"
                [disabled]="modalSubmitting()"
                class="bg-sky-400 hover:bg-sky-300 disabled:opacity-50 text-slate-950 font-semibold text-xs px-4 py-2 rounded-lg"
              >
                {{ modalSubmitting() ? 'Creating...' : 'Create User' }}
              </button>
            </div>
          </form>
        </div>
      </div>
    }

    <!-- Reset Password Modal -->
    @if (resetTarget(); as target) {
      <div class="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
        <div class="bg-slate-800 border border-slate-700 rounded-xl w-full max-w-md p-6 space-y-4">
          <div class="flex items-center justify-between">
            <h3 class="text-base font-semibold text-slate-100">Reset Password</h3>
            <button (click)="resetTarget.set(null)" class="text-slate-400 hover:text-slate-200">
              <lucide-icon [img]="X" [size]="18" aria-hidden="true"></lucide-icon>
            </button>
          </div>

          <p class="text-xs text-slate-400">
            Set a new password for <span class="text-slate-200 font-medium">{{ target.email || target.phone || target.uid }}</span>.
          </p>

          @if (modalError()) {
            <div class="bg-red-950 border border-red-900 text-red-200 rounded-lg p-2.5 text-xs">
              {{ modalError() }}
            </div>
          }

          <form (submit)="submitResetPassword($event)" class="space-y-3">
            <div>
              <label class="block text-xs font-medium text-slate-300 mb-1">New Password</label>
              <input
                type="password"
                required
                minlength="6"
                [(ngModel)]="resetPasswordValue"
                name="resetPasswordValue"
                placeholder="Minimum 6 characters"
                class="w-full bg-slate-950 border border-slate-700 focus:border-sky-400 rounded-lg px-3 py-2 text-sm text-slate-100 outline-none"
              />
            </div>

            <div class="flex justify-end gap-2 pt-2">
              <button
                type="button"
                (click)="resetTarget.set(null)"
                class="px-3.5 py-2 text-xs font-medium text-slate-300 hover:text-white"
              >
                Cancel
              </button>
              <button
                type="submit"
                [disabled]="modalSubmitting()"
                class="bg-sky-400 hover:bg-sky-300 disabled:opacity-50 text-slate-950 font-semibold text-xs px-4 py-2 rounded-lg"
              >
                {{ modalSubmitting() ? 'Updating...' : 'Update Password' }}
              </button>
            </div>
          </form>
        </div>
      </div>
    }

    <!-- Delete User Modal -->
    @if (deleteTarget(); as target) {
      <div class="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4">
        <div class="bg-slate-800 border border-slate-700 rounded-xl w-full max-w-md p-6 space-y-4">
          <div class="flex items-center justify-between">
            <h3 class="text-base font-semibold text-slate-100">Delete User</h3>
            <button (click)="deleteTarget.set(null)" class="text-slate-400 hover:text-slate-200">
              <lucide-icon [img]="X" [size]="18" aria-hidden="true"></lucide-icon>
            </button>
          </div>

          <p class="text-sm text-slate-300">
            Are you sure you want to delete <span class="font-semibold text-white">{{ target.email || target.phone || target.uid }}</span>? This action cannot be undone.
          </p>

          @if (modalError()) {
            <div class="bg-red-950 border border-red-900 text-red-200 rounded-lg p-2.5 text-xs">
              {{ modalError() }}
            </div>
          }

          <div class="flex justify-end gap-2 pt-2">
            <button
              type="button"
              (click)="deleteTarget.set(null)"
              class="px-3.5 py-2 text-xs font-medium text-slate-300 hover:text-white"
            >
              Cancel
            </button>
            <button
              type="button"
              (click)="confirmDeleteUser()"
              [disabled]="modalSubmitting()"
              class="bg-red-500 hover:bg-red-400 disabled:opacity-50 text-white font-semibold text-xs px-4 py-2 rounded-lg"
            >
              {{ modalSubmitting() ? 'Deleting...' : 'Delete User' }}
            </button>
          </div>
        </div>
      </div>
    }
  `,
})
export class AuthPanelComponent {
  private http = inject(HttpClient);

  projectId = input.required<string>();
  authUrl = input<string>('');

  readonly Users = Users;
  readonly KeyRound = KeyRound;
  readonly Mail = Mail;
  readonly Phone = Phone;
  readonly Globe = Globe;
  readonly Copy = Copy;
  readonly Check = Check;
  readonly Plus = Plus;
  readonly Search = Search;
  readonly Trash2 = Trash2;
  readonly Ban = Ban;
  readonly CheckCircle2 = CheckCircle2;
  readonly RefreshCw = RefreshCw;
  readonly X = X;
  readonly ChevronLeft = ChevronLeft;
  readonly ChevronRight = ChevronRight;
  readonly Lock = Lock;
  readonly Pencil = Pencil;
  readonly ChevronDown = ChevronDown;

  expandedProvider = signal<'email' | 'google' | 'phone' | null>('email');

  activeTab = signal<AuthTab>('users');
  copiedKey = signal<string>('');

  // Users state
  users = signal<AppUserRecord[]>([]);
  totalUsers = signal(0);
  page = signal(1);
  readonly pageSize = 10;
  searchQuery = '';
  usersLoading = signal(false);
  usersError = signal('');

  // Providers state
  providersLoading = signal(false);
  providersSaving = signal(false);
  providersSaved = signal(false);
  providersError = signal('');
  providersForm: AuthProvidersConfig = {
    email_password_enabled: false,
    email_enumeration_protection: true,
    google_enabled: false,
    google_client_id: '',
    google_client_secret: '',
    phone_password_enabled: false,
    phone_otp_enabled: false,
  };

  // Modals
  showAddModal = signal(false);
  addUserMode: 'email' | 'phone' = 'email';
  addUserEmail = '';
  addUserPhone = '';
  addUserPassword = '';
  addUserDisplayName = '';

  resetTarget = signal<AppUserRecord | null>(null);
  resetPasswordValue = '';
  deleteTarget = signal<AppUserRecord | null>(null);
  modalSubmitting = signal(false);
  modalError = signal('');

  constructor() {
    effect(
      () => {
        const pid = this.projectId();
        if (pid) {
          this.page.set(1);
          this.loadUsers();
          this.loadProviders();
        }
      },
      { allowSignalWrites: true },
    );
  }

  tabClass(tab: AuthTab): string {
    const base = 'pb-3 text-sm font-medium border-b-2 transition-colors flex items-center gap-2 -mb-px';
    return this.activeTab() === tab
      ? `${base} border-sky-400 text-sky-400`
      : `${base} border-transparent text-slate-400 hover:text-slate-200`;
  }

  toggleProviderExpand(provider: 'email' | 'google' | 'phone') {
    this.expandedProvider.set(this.expandedProvider() === provider ? null : provider);
  }

  statusPillClass(enabled: boolean): string {
    return enabled
      ? 'inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-xs font-medium bg-emerald-500/10 text-emerald-400 border border-emerald-500/20'
      : 'inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-xs font-medium bg-slate-800 text-slate-400 border border-slate-700';
  }

  statusDotClass(enabled: boolean): string {
    return enabled ? 'w-1.5 h-1.5 rounded-full bg-emerald-400' : 'w-1.5 h-1.5 rounded-full bg-slate-500';
  }

  googleRedirectUri(): string {
    const base = this.authUrl()?.trim();
    if (base) {
      return `${base.replace(/\/$/, '')}/__/auth/handler`;
    }
    const host = typeof window !== 'undefined' && window.location.hostname ? window.location.hostname : 'localhost';
    return `http://${host}:9099/__/auth/handler`;
  }

  loadUsers() {
    const pid = this.projectId();
    if (!pid) return;
    this.usersLoading.set(true);
    this.usersError.set('');

    let params = new HttpParams()
      .set('page', this.page().toString())
      .set('page_size', this.pageSize.toString());
    if (this.searchQuery.trim()) {
      params = params.set('q', this.searchQuery.trim());
    }

    this.http
      .get<PaginatedAppUsers>(`/api/apps/${encodeURIComponent(pid)}/auth/users`, { params })
      .subscribe({
        next: (res) => {
          this.users.set(res.users);
          this.totalUsers.set(res.total);
          this.usersLoading.set(false);
        },
        error: (err) => {
          this.usersLoading.set(false);
          this.usersError.set(err.error?.error || 'Failed to load users');
        },
      });
  }

  loadProviders() {
    const pid = this.projectId();
    if (!pid) return;
    this.providersLoading.set(true);
    this.providersError.set('');
    this.providersSaved.set(false);

    this.http
      .get<AuthProvidersConfig>(`/api/apps/${encodeURIComponent(pid)}/auth/providers`)
      .subscribe({
        next: (cfg) => {
          this.providersForm = { ...cfg };
          this.providersLoading.set(false);
        },
        error: (err) => {
          this.providersLoading.set(false);
          this.providersError.set(err.error?.error || 'Failed to load provider settings');
        },
      });
  }

  saveProviders() {
    const pid = this.projectId();
    if (!pid) return;
    this.providersSaving.set(true);
    this.providersError.set('');
    this.providersSaved.set(false);

    this.http
      .put<AuthProvidersConfig>(
        `/api/apps/${encodeURIComponent(pid)}/auth/providers`,
        this.providersForm,
      )
      .subscribe({
        next: (cfg) => {
          this.providersForm = { ...cfg };
          this.providersSaving.set(false);
          this.providersSaved.set(true);
        },
        error: (err) => {
          this.providersSaving.set(false);
          this.providersError.set(err.error?.error || 'Failed to save provider settings');
        },
      });
  }

  onSearchSubmit(event: Event) {
    event.preventDefault();
    this.page.set(1);
    this.loadUsers();
  }

  totalPages(): number {
    return Math.max(1, Math.ceil(this.totalUsers() / this.pageSize));
  }

  pageStart(): number {
    return (this.page() - 1) * this.pageSize + 1;
  }

  pageEnd(): number {
    return Math.min(this.page() * this.pageSize, this.totalUsers());
  }

  prevPage() {
    if (this.page() > 1) {
      this.page.update((p) => p - 1);
      this.loadUsers();
    }
  }

  nextPage() {
    if (this.page() < this.totalPages()) {
      this.page.update((p) => p + 1);
      this.loadUsers();
    }
  }

  openAddUserModal() {
    this.addUserMode = 'email';
    this.addUserEmail = '';
    this.addUserPhone = '';
    this.addUserPassword = '';
    this.addUserDisplayName = '';
    this.modalError.set('');
    this.showAddModal.set(true);
  }

  submitAddUser(event: Event) {
    event.preventDefault();
    const pid = this.projectId();
    if (!pid) return;
    this.modalSubmitting.set(true);
    this.modalError.set('');

    const payload =
      this.addUserMode === 'email'
        ? {
            email: this.addUserEmail.trim(),
            password: this.addUserPassword,
            display_name: this.addUserDisplayName.trim() || null,
            provider: 'password',
          }
        : {
            phone: this.addUserPhone.trim(),
            password: this.addUserPassword,
            display_name: this.addUserDisplayName.trim() || null,
            provider: 'phone',
          };

    this.http
      .post<AppUserRecord>(`/api/apps/${encodeURIComponent(pid)}/auth/users`, payload)
      .subscribe({
        next: () => {
          this.modalSubmitting.set(false);
          this.showAddModal.set(false);
          this.page.set(1);
          this.loadUsers();
        },
        error: (err) => {
          this.modalSubmitting.set(false);
          this.modalError.set(err.error?.error || 'Failed to create user');
        },
      });
  }

  toggleUserDisabled(user: AppUserRecord) {
    const pid = this.projectId();
    if (!pid) return;
    this.http
      .patch<AppUserRecord>(
        `/api/apps/${encodeURIComponent(pid)}/auth/users/${encodeURIComponent(user.uid)}`,
        { disabled: !user.disabled },
      )
      .subscribe({
        next: (updated) => {
          this.users.update((list) => list.map((u) => (u.uid === updated.uid ? updated : u)));
        },
        error: (err) => {
          this.usersError.set(err.error?.error || 'Failed to update user status');
        },
      });
  }

  openResetPasswordModal(user: AppUserRecord) {
    this.resetPasswordValue = '';
    this.modalError.set('');
    this.resetTarget.set(user);
  }

  submitResetPassword(event: Event) {
    event.preventDefault();
    const pid = this.projectId();
    const target = this.resetTarget();
    if (!pid || !target) return;
    this.modalSubmitting.set(true);
    this.modalError.set('');

    this.http
      .post(
        `/api/apps/${encodeURIComponent(pid)}/auth/users/${encodeURIComponent(target.uid)}/reset-password`,
        { password: this.resetPasswordValue },
      )
      .subscribe({
        next: () => {
          this.modalSubmitting.set(false);
          this.resetTarget.set(null);
        },
        error: (err) => {
          this.modalSubmitting.set(false);
          this.modalError.set(err.error?.error || 'Failed to reset password');
        },
      });
  }

  openDeleteModal(user: AppUserRecord) {
    this.modalError.set('');
    this.deleteTarget.set(user);
  }

  confirmDeleteUser() {
    const pid = this.projectId();
    const target = this.deleteTarget();
    if (!pid || !target) return;
    this.modalSubmitting.set(true);
    this.modalError.set('');

    this.http
      .delete(
        `/api/apps/${encodeURIComponent(pid)}/auth/users/${encodeURIComponent(target.uid)}`,
      )
      .subscribe({
        next: () => {
          this.modalSubmitting.set(false);
          this.deleteTarget.set(null);
          this.loadUsers();
        },
        error: (err) => {
          this.modalSubmitting.set(false);
          this.modalError.set(err.error?.error || 'Failed to delete user');
        },
      });
  }

  providerLabel(prov: string): string {
    switch (prov) {
      case 'google.com':
      case 'google':
        return 'Google';
      case 'password':
        return 'Password';
      case 'phone':
        return 'Phone';
      default:
        return prov;
    }
  }

  providerBadgeClass(prov: string): string {
    const base = 'inline-flex items-center px-2 py-0.5 rounded text-[11px] font-medium border';
    switch (prov) {
      case 'google.com':
      case 'google':
        return `${base} bg-emerald-500/10 text-emerald-300 border-emerald-500/30`;
      case 'phone':
        return `${base} bg-violet-500/10 text-violet-300 border-violet-500/30`;
      default:
        return `${base} bg-sky-500/10 text-sky-300 border-sky-500/30`;
    }
  }

  formatTimestamp(epochStr: string): string {
    const secs = Number(epochStr);
    if (!Number.isFinite(secs) || secs <= 0) {
      return epochStr;
    }
    return new Date(secs * 1000).toLocaleString();
  }

  copyText(text: string, key: string) {
    if (typeof navigator !== 'undefined' && navigator.clipboard) {
      navigator.clipboard.writeText(text);
      this.copiedKey.set(key);
      setTimeout(() => {
        if (this.copiedKey() === key) {
          this.copiedKey.set('');
        }
      }, 1800);
    }
  }
}
