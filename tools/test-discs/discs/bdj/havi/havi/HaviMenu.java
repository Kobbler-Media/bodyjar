package havi;

import java.awt.Color;
import java.awt.Component;
import java.awt.Font;
import java.awt.Graphics;
import java.awt.Image;
import java.awt.event.FocusEvent;
import java.awt.event.FocusListener;

import org.dvb.ui.DVBBufferedImage;
import org.havi.ui.HContainer;
import org.havi.ui.HGraphicButton;
import org.havi.ui.HStaticText;
import org.havi.ui.HTextButton;
import org.havi.ui.HDefaultTextLayoutManager;
import org.havi.ui.HToggleButton;
import org.havi.ui.HToggleGroup;
import org.havi.ui.HVisible;
import org.havi.ui.event.HActionEvent;
import org.havi.ui.event.HActionListener;

import testdisc.PixelText;
import testdisc.TestXlet;

/** A menu built only from HAVi widgets: text, graphic and toggle buttons with focus traversal. */
public class HaviMenu extends TestXlet implements HActionListener, FocusListener {
    private HStaticText status;

    protected Component content() {
        return null;
    }

    private static Image face(String label, Color fill, Color text) {
        DVBBufferedImage image = new DVBBufferedImage(400, 80);
        Graphics g = image.createGraphics();
        g.setColor(fill);
        g.fillRect(0, 0, 400, 80);
        g.setColor(text);
        PixelText.draw(g, label, (400 - PixelText.width(label, 5)) / 2, 22, 5);
        g.dispose();
        return image;
    }

    protected void test() throws Exception {
        HContainer panel = new HContainer(0, 0, 1920, 1080);
        Font font = new Font(null, Font.PLAIN, 40);
        status = new HStaticText("choose", 200, 120, 800, 80, font, Color.white, new Color(16, 24, 64), new HDefaultTextLayoutManager());
        status.setBackgroundMode(HVisible.BACKGROUND_FILL);
        status.setHorizontalAlignment(HVisible.HALIGN_LEFT);
        panel.add(status);

        HTextButton[] text = new HTextButton[2];
        for (int i = 0; i < text.length; i++) {
            text[i] = new HTextButton("Text " + i, 200, 260 + 120 * i, 400, 80, font, Color.white, new Color(48, 72, 160), new HDefaultTextLayoutManager());
            text[i].setBackgroundMode(HVisible.BACKGROUND_FILL);
            text[i].setName("text" + i);
        }
        Color dark = new Color(20, 20, 20);
        HGraphicButton picture = new HGraphicButton(face("GRAPHIC", new Color(48, 72, 160), Color.white),
                face("GRAPHIC", new Color(250, 200, 40), dark), face("GRAPHIC", new Color(210, 40, 40), Color.white), 200, 500, 400, 80);
        picture.setName("picture");
        HToggleGroup group = new HToggleGroup();
        HToggleButton[] toggle = new HToggleButton[2];
        for (int i = 0; i < toggle.length; i++) {
            Image off = face("OFF " + i, new Color(48, 72, 160), Color.white);
            Image focused = face("OFF " + i, new Color(250, 200, 40), dark);
            Image on = face("ON " + i, new Color(40, 180, 90), Color.white);
            Image both = face("ON " + i, new Color(250, 200, 40), dark);
            toggle[i] = new HToggleButton(off, focused, on, both, 700, 260 + 120 * i, 400, 80, i == 0, group);
            toggle[i].setName("toggle" + i);
        }

        text[0].setFocusTraversal(null, text[1], null, toggle[0]);
        text[1].setFocusTraversal(text[0], picture, null, toggle[1]);
        picture.setFocusTraversal(text[1], null, null, null);
        toggle[0].setFocusTraversal(null, toggle[1], text[0], null);
        toggle[1].setFocusTraversal(toggle[0], null, text[1], null);
        HTextButton[] both = text;
        for (int i = 0; i < both.length; i++) {
            wire(panel, both[i]);
        }
        wire(panel, picture);
        for (int i = 0; i < toggle.length; i++) {
            wire(panel, toggle[i]);
        }
        scene.add(panel);
        scene.validate();
        scene.repaint();
        text[0].requestFocus();
    }

    private void wire(HContainer panel, HGraphicButton button) {
        button.addHActionListener(this);
        button.addFocusListener(this);
        button.setActionCommand(button.getName());
        panel.add(button);
    }

    private void wire(HContainer panel, HTextButton button) {
        button.addHActionListener(this);
        button.addFocusListener(this);
        button.setActionCommand(button.getName());
        panel.add(button);
    }

    public void actionPerformed(java.awt.event.ActionEvent event) {
        board.say("action " + event.getActionCommand());
        status.setTextContent(event.getActionCommand(), HVisible.ALL_STATES);
        status.repaint();
    }

    public void focusGained(FocusEvent event) {
        board.say("focus " + ((Component) event.getSource()).getName());
    }

    public void focusLost(FocusEvent event) {
    }
}
