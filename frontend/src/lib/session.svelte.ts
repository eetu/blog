import { api, type User } from "./api.ts";

class Session {
  user = $state<User | null>(null);
  anyName = $state(false);
  /** False until the first answer, so nothing flashes a sign-in button. */
  known = $state(false);

  load = async () => {
    try {
      const me = await api.me();
      this.user = me.user;
      this.anyName = me.any_name;
    } finally {
      this.known = true;
    }
  };

  signIn = async (name: string) => {
    this.user = await api.signIn(name);
  };

  signOut = async () => {
    await api.signOut();
    this.user = null;
  };
}

export const session = new Session();
