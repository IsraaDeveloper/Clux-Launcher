import { useState } from "react";

interface OnboardingProps {
  onDone: (name: string) => void;
  version?: string;
}

const USERNAME_PATTERN = /^[A-Za-z0-9_]{1,16}$/;

export function Onboarding({ onDone, version = "0.1.0" }: OnboardingProps) {
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);

  const submit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const candidate = name.trim();
    if (!USERNAME_PATTERN.test(candidate)) {
      setError("Nama harus 1–16 karakter dan hanya boleh berisi huruf, angka, atau garis bawah.");
      return;
    }
    setError(null);
    onDone(candidate);
  };

  return (
    <section className="onboarding" aria-labelledby="onboarding-title">
      <div className="onboarding__inner">
        <p className="kicker">
          <span className="kicker__dot" aria-hidden="true" />
          <span>Sebelum mulai</span>
          <span className="kicker__sep" aria-hidden="true">
            /
          </span>
          <span className="kicker__strong">Profil offline</span>
        </p>

        <h1 className="display onboarding__display" id="onboarding-title">
          Siapa nama
          <br />
          <em>pemainnya?</em>
        </h1>

        <p className="lede">
          Nama ini dipakai sebagai profil offline untuk singleplayer. Bisa diganti kapan saja di Pengaturan — dan
          nanti, saat akun Microsoft hadir, profil ini tetap tersimpan sebagai cadangan.
        </p>

        <form className="onboarding__form" onSubmit={submit} noValidate>
          <label className="onboarding__field" htmlFor="onboarding-name">
            <span className="mono" aria-hidden="true">
              Nama
            </span>
            <input
              id="onboarding-name"
              name="username"
              type="text"
              value={name}
              onChange={(event) => {
                setName(event.target.value);
                setError(null);
              }}
              maxLength={16}
              placeholder="Steve"
              autoFocus
              autoComplete="off"
              autoCapitalize="off"
              spellCheck={false}
              aria-invalid={error ? true : undefined}
              aria-describedby={error ? "onboarding-error" : "onboarding-helper"}
            />
          </label>

          <div className="onboarding__helper" id="onboarding-helper">
            <span>01 — Identitas</span>
            <span>Maks. 16 karakter · A–Z, 0–9, _</span>
          </div>

          {error ? (
            <p className="onboarding__error" id="onboarding-error" role="alert">
              {error}
            </p>
          ) : null}

          <div className="onboarding__actions">
            <button type="submit" className="btn btn--primary">
              Mulai
              <span className="btn__arrow" aria-hidden="true">
                →
              </span>
            </button>
            <span className="mono">Tanpa akun · Tanpa kata sandi</span>
          </div>
        </form>
      </div>

      <footer className="onboarding__foot">
        <span>Clux Launcher — Edisi Windows v{version}</span>
        <span>Minecraft: Java Edition</span>
      </footer>
    </section>
  );
}
