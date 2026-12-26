package org.slf4j;

/** Stands in for the logger factory. */
public final class LoggerFactory {
    private LoggerFactory() {}

    public static Logger getLogger(Class<?> type) {
        return new Logger();
    }
}
