import { inject } from '@angular/core';
import { CanActivateFn, Router } from '@angular/router';
import { HttpClient } from '@angular/common/http';
import { ConfigService } from './config.service';
import { catchError, map, of, switchMap } from 'rxjs';

export const authGuard: CanActivateFn = () => {
  const configService = inject(ConfigService);
  const http = inject(HttpClient);
  const router = inject(Router);

  return configService.loadConfig().pipe(
    switchMap((cfg) => {
      if (!cfg.has_admin) {
        router.navigate(['/no-admin']);
        return of(false);
      }
      return http.get('/api/me').pipe(
        map(() => true),
        catchError(() => {
          router.navigate(['/login']);
          return of(false);
        })
      );
    }),
    catchError(() => {
      router.navigate(['/login']);
      return of(false);
    })
  );
};
