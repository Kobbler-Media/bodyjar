package java.text;

import java.util.Locale;

/** Boundaries for western text and between the characters of Chinese, Japanese and Korean, whatever the locale. */
public abstract class BreakIterator implements Cloneable {
    public static final int DONE = -1;

    protected BreakIterator() {}

    public Object clone() {
        return super.clone();
    }

    public abstract int first();

    public abstract int last();

    public abstract int next(int n);

    public abstract int next();

    public abstract int previous();

    public abstract int following(int offset);

    public int preceding(int offset) {
        int at = following(offset);
        while (at >= offset && at != DONE) {
            at = previous();
        }
        return at;
    }

    public boolean isBoundary(int offset) {
        return offset == 0 || following(offset - 1) == offset;
    }

    public abstract int current();

    public abstract CharacterIterator getText();

    public void setText(String text) {
        setText(new StringCharacterIterator(text));
    }

    public abstract void setText(CharacterIterator text);

    public static BreakIterator getCharacterInstance() {
        return new TextBreaks(new CharacterBreaks());
    }

    public static BreakIterator getCharacterInstance(Locale where) {
        return getCharacterInstance();
    }

    public static BreakIterator getWordInstance() {
        return new TextBreaks(new WordBreaks());
    }

    public static BreakIterator getWordInstance(Locale where) {
        return getWordInstance();
    }

    public static BreakIterator getLineInstance() {
        return new TextBreaks(new LineBreaks());
    }

    public static BreakIterator getLineInstance(Locale where) {
        return getLineInstance();
    }

    public static BreakIterator getSentenceInstance() {
        return new TextBreaks(new SentenceBreaks());
    }

    public static BreakIterator getSentenceInstance(Locale where) {
        return getSentenceInstance();
    }

    public static synchronized Locale[] getAvailableLocales() {
        return new Locale[] {Locale.US};
    }
}
