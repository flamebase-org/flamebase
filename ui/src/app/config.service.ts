import { Injectable, inject } from '@angular/core';
import { HttpClient } from '@angular/common/http';
import { Observable, tap } from 'rxjs';

export interface AdminConfig {
  mode: string;
  has_admin: boolean;
  services_enabled: {
    auth: boolean;
    flamestore: boolean;
    storage: boolean;
    functions: boolean;
  };
}

@Injectable({
  providedIn: 'root',
})
export class ConfigService {
  private http = inject(HttpClient);
  private currentConfig: AdminConfig | null = null;

  loadConfig(): Observable<AdminConfig> {
    return this.http.get<AdminConfig>('/api/config').pipe(
      tap((cfg) => {
        this.currentConfig = cfg;
      })
    );
  }

  getConfig(): AdminConfig | null {
    return this.currentConfig;
  }
}
