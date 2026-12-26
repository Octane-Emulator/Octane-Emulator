package org.slf4j;

/** Stands in for the logger. The emulator logs an error and carries on; an oracle has to stop. */
public final class Logger {
    public void error(String message, Throwable cause) {
        throw new AssertionError(message, cause);
    }
}
