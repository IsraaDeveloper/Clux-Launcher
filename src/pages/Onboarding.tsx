import { useState } from "react";

interface OnboardingProps {
  onDone: (name: string) => void;
}

const USERNAME_PATTERN = /^[A-Za-z0-9_]{3,16}$/;

export function Onboarding({ onDone }: OnboardingProps) {
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);

  const submit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const candidate = name.trim();
    if (!USERNAME_PATTERN.test(candidate)) {
      setError("Nama harus 3–16 karakter dan hanya boleh berisi huruf, angka, atau garis bawah.");
      return;
    }
    setError(null);
    onDone(candidate);
  };

  return (
    <section className="onboarding" aria-labelledby="onboarding-title">
      <div className="onboarding__panel">
        <p className="onboarding__wordmark">Clux</p>
        <h1 className="onboarding__title" id="onboarding-title">
          Nama pemain
        </h1>
        <p className="onboarding__desc">
          Profil offline untuk singleplayer. Bisa diubah kapan saja di Pengaturan.
        </p>

        <form className="onboarding__form" onSubmit={submit} noValidate>
          <label className="field" htmlFor="onboarding-name">
            <span className="label">Nama</span>
            <input
              id="onboarding-name"
              className="input"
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
              aria-describedby={error ? "onboarding-error" : "onboarding-hint"}
            />
          </label>

          {error ? (
            <p className="field__error" id="onboarding-error" role="alert">
              {error}
            </p>
          ) : (
            <p className="hint" id="onboarding-hint">
              3–16 karakter: huruf, angka, garis bawah.
            </p>
          )}

          <button type="submit" className="btn btn--primary">
            Lanjut
          </button>
        </form>
      </div>
    </section>
  );
}
